//! 自作入力のpreview/exportを計測する開発用入口。通常アプリの保存先は使わない。
use soraepub_core::app::{self, ManuscriptInput};
use std::{error::Error, path::PathBuf, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().collect();
    if args.len() != 3 {
        return Err("performance_probe 入力.json 新規出力フォルダ".into());
    }
    let out = PathBuf::from(&args[2]);
    std::fs::create_dir(&out)?;
    let data = std::fs::read(&args[1])?;
    let start = Instant::now();
    let input: ManuscriptInput = serde_json::from_slice(&data)?;
    let decode_ms = start.elapsed().as_secs_f64() * 1000.;
    let mut rows = Vec::new();
    for trial in 0..3 {
        let start = Instant::now();
        let preview = app::preview(&input)?;
        let preview_ms = start.elapsed().as_secs_f64() * 1000.;
        if !preview.diagnostics.is_empty() {
            return Err(format!("{:?}", preview.diagnostics).into());
        }
        let xhtml_bytes = preview.xhtml.len();
        drop(preview);
        let start = Instant::now();
        let bytes = app::export(&input)?;
        let export_ms = start.elapsed().as_secs_f64() * 1000.;
        let start = Instant::now();
        if trial == 0 {
            std::fs::write(out.join("book.epub"), &bytes)?;
        }
        rows.push(serde_json::json!({"trial":trial,"preview_ms":preview_ms,"export_ms":export_ms,
            "epub_write_ms":if trial == 0 { Some(start.elapsed().as_secs_f64()*1000.) } else { None },
            "preview_xhtml_bytes":xhtml_bytes,"epub_bytes":bytes.len()}));
    }
    let record = serde_json::json!({"decode_ms":decode_ms,"source_bytes":input.source.len(),
        "source_characters":input.source.chars().count(),"assets":input.assets.len(),
        "asset_bytes":input.assets.iter().map(|a| a.data.len()).sum::<usize>(),"trials":rows});
    std::fs::write(
        out.join("metrics.json"),
        serde_json::to_vec_pretty(&record)?,
    )?;
    println!("{}", out.display());
    Ok(())
}
