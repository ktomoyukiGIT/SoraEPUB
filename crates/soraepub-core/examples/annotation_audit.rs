//! 固定したUTF-8原稿群を、ネットワークや原稿書換えなしで同じコアへ通す。
use soraepub_core::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    io::Read,
    path::PathBuf,
};
fn asset_paths(value: &serde_json::Value, paths: &mut BTreeSet<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for key in ["path", "image"] {
                if let Some(path) = map.get(key).and_then(|v| v.as_str()) {
                    paths.insert(path.into());
                }
            }
            for child in map.values() {
                asset_paths(child, paths);
            }
        }
        serde_json::Value::Array(values) => {
            for child in values {
                asset_paths(child, paths);
            }
        }
        _ => {}
    }
}
// ローカルZIP中の明示参照だけを読む。画像の説明/寸法による推定・ネット取得はしない。
fn local_zip_assets(book: &Book, file: &std::path::Path) -> Result<Vec<EpubAsset>, Box<dyn Error>> {
    let mut paths = BTreeSet::new();
    asset_paths(&serde_json::to_value(book)?, &mut paths);
    if paths.is_empty() {
        return Ok(vec![]);
    }
    let mut archive = zip::ZipArchive::new(std::fs::File::open(file)?)?;
    let mut assets = Vec::new();
    for path in paths {
        let mut image = archive.by_name(&path)?;
        if image.is_dir() || image.size() > 64 * 1024 * 1024 {
            return Err("画像資産の上限または形式が不正".into());
        }
        let mut data = Vec::new();
        image.read_to_end(&mut data)?;
        let media_type = match std::path::Path::new(&path)
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            _ => return Err("未対応の画像形式".into()),
        };
        assets.push(EpubAsset {
            path,
            media_type: media_type.into(),
            data,
            cover: false,
        });
    }
    Ok(assets)
}
fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().collect();
    let root = PathBuf::from(args.get(1).ok_or("原稿フォルダが必要です")?);
    let out = PathBuf::from(args.get(2).ok_or("記録先フォルダが必要です")?);
    let zip_assets = args.get(3).is_some_and(|v| v == "--assets-from-local-zip");
    if args.len() > 3 && !zip_assets {
        return Err("未知のオプション".into());
    }
    std::fs::create_dir_all(&out)?;
    let manifest: Vec<serde_json::Value> =
        serde_json::from_slice(&std::fs::read(root.join("manifest.json"))?)?;
    let mut rows = Vec::new();
    for entry in manifest {
        let slug = entry["slug"].as_str().ok_or("slugがありません")?;
        let source = std::fs::read_to_string(root.join(format!("{slug}.txt")))?;
        let (mut book, diagnostics) =
            import_aozora_text(entry["title"].as_str().unwrap_or(""), &source);
        book.creator = entry["author"].as_str().unwrap_or("").into();
        book.identifier = format!("urn:soraepub:audit:{slug}");
        let mut breakdown = BTreeMap::<String, usize>::new();
        for d in &diagnostics {
            *breakdown.entry(d.message.clone()).or_default() += 1;
        }
        let xhtml = match render_book_xhtml(&book) {
            Ok(x) => {
                std::fs::write(out.join(format!("{slug}.xhtml")), x)?;
                None
            }
            Err(e) => Some(e.to_string()),
        };
        let assets = if zip_assets {
            local_zip_assets(&book, &root.join(format!("{slug}.zip")))?
        } else {
            vec![]
        };
        let epub = match export_epub_with_assets(&book, &assets) {
            Ok(x) => {
                std::fs::write(out.join(format!("{slug}.epub")), x)?;
                None
            }
            Err(e) => Some(e.to_string()),
        };
        println!(
            "{slug}: {}件 / XHTML {} / EPUB {}",
            diagnostics.len(),
            if xhtml.is_none() { "成功" } else { "失敗" },
            if epub.is_none() { "成功" } else { "失敗" }
        );
        rows.push(serde_json::json!({"slug":slug,"title":entry["title"],"author":entry["author"],"source_bytes":source.len(),"asset_names":assets.iter().map(|a|&a.path).collect::<Vec<_>>(),"annotations":source.matches("［＃").count(),"diagnostic_count":diagnostics.len(),"diagnostics":diagnostics,"breakdown":breakdown,"xhtml_error":xhtml,"epub_error":epub}));
    }
    std::fs::write(
        out.join("diagnostics.json"),
        serde_json::to_vec_pretty(
            &serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"works":rows}),
        )?,
    )?;
    Ok(())
}
