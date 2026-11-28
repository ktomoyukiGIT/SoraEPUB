//! 使い方: cargo run -p soraepub-core --example convert -- input.txt output.epub [画像フォルダ]
use soraepub_core::{
    export_epub_with_assets, import_aozora_text, Block, DecorationKind, EpubAsset, StructuredBlock,
};
use std::collections::BTreeSet;
use std::path::Path;

fn image_paths(blocks: &[Block], paths: &mut BTreeSet<String>) {
    for block in blocks {
        match block {
            Block::Paragraph(content)
            | Block::Structured(StructuredBlock::Heading { content, .. })
            | Block::Structured(StructuredBlock::Caption { content }) => {
                for range in &content.ranges {
                    if let DecorationKind::GaijiImage { path, .. } = &range.kind {
                        paths.insert(path.clone());
                    }
                }
            }
            Block::Structured(
                StructuredBlock::Illustration { path, .. }
                | StructuredBlock::SectionStart {
                    image: Some(path), ..
                },
            ) => {
                paths.insert(path.clone());
            }
            Block::Structured(
                StructuredBlock::AfterText { blocks }
                | StructuredBlock::CaptionGroup { blocks }
                | StructuredBlock::Table { blocks, .. }
                | StructuredBlock::TableRow { blocks }
                | StructuredBlock::List { blocks, .. }
                | StructuredBlock::ParagraphLayout { blocks, .. }
                | StructuredBlock::LineMeasure { blocks, .. }
                | StructuredBlock::Boxed { blocks }
                | StructuredBlock::Horizontal { blocks }
                | StructuredBlock::PageCentered { blocks }
                | StructuredBlock::TextAligned { blocks, .. }
                | StructuredBlock::GroundAligned { blocks, .. }
                | StructuredBlock::Indent { blocks, .. }
                | StructuredBlock::EndAligned { blocks, .. }
                | StructuredBlock::HangingIndent { blocks, .. },
            ) => image_paths(blocks, paths),
            _ => {}
        }
    }
}

fn load_asset(root: &Path, path: &str) -> Result<EpubAsset, Box<dyn std::error::Error>> {
    let root = root.canonicalize()?;
    let file = root.join(path).canonicalize()?;
    if !file.starts_with(&root) {
        return Err(format!("画像フォルダの外部は参照できません: {path}").into());
    }
    let extension = file
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let media_type = match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        _ => return Err(format!("未対応の画像形式です（PNG/JPEG/GIFのみ）: {path}").into()),
    };
    Ok(EpubAsset {
        path: path.into(),
        media_type: media_type.into(),
        data: std::fs::read(file)?,
        cover: false,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args: Vec<_> = std::env::args_os().collect();
    let split = args.iter().any(|v| v == "--split-at-large-headings");
    args.retain(|v| v != "--split-at-large-headings");
    if args.len() == 2 && (args[1] == "--version" || args[1] == "-V") {
        println!("SoraEPUB {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if !(3..=4).contains(&args.len()) {
        eprintln!("使い方: convert 入力.txt 出力.epub [画像フォルダ] [--split-at-large-headings]");
        std::process::exit(2);
    }
    let input = Path::new(&args[1]);
    let source = std::fs::read_to_string(input)?;
    let title = input.file_stem().and_then(|p| p.to_str()).unwrap_or("無題");
    let (mut book, diagnostics) = import_aozora_text(title, &source);
    book.metadata.split_at_large_headings = split;
    for d in &diagnostics {
        eprintln!("バイト位置 {}: {}", d.byte_offset, d.message);
    }
    let root = args.get(3).map(Path::new).unwrap_or_else(|| {
        input
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
    });
    let mut paths = BTreeSet::new();
    for chapter in &book.chapters {
        image_paths(&chapter.blocks, &mut paths);
    }
    let assets: Vec<_> = paths
        .iter()
        .map(|path| load_asset(root, path))
        .collect::<Result<_, _>>()?;
    let epub = export_epub_with_assets(&book, &assets)?;
    std::fs::write(&args[2], epub)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn collects_footer_resources_through_after_text() {
        let (book, d) = import_aozora_text(
            "",
            "本文\n［＃本文終わり］\n［＃図（a.png）入る］\n※［＃画像外字（g.png）：字］",
        );
        assert!(d.is_empty());
        let mut paths = BTreeSet::new();
        image_paths(&book.chapters[0].blocks, &mut paths);
        assert_eq!(
            paths.into_iter().collect::<Vec<_>>(),
            vec!["a.png", "g.png"]
        );
    }
    #[test]
    fn collects_image_gaiji_inside_structured_captions() {
        let (book, d) = import_aozora_text(
            "",
            "［＃キャプション］※［＃画像外字（g.png）：字］［＃キャプション終わり］",
        );
        assert!(d.is_empty());
        let mut paths = BTreeSet::new();
        image_paths(&book.chapters[0].blocks, &mut paths);
        assert_eq!(paths.into_iter().collect::<Vec<_>>(), vec!["g.png"]);
    }
    #[test]
    fn collects_inline_gaiji_from_headings_and_nested_paragraphs_once() {
        let (book, diagnostics) = import_aozora_text("", "※［＃画像外字（g.png）：外字］［＃中見出し］\n［＃ここから2字下げ］\n※［＃画像外字（g.png）：外字］\n［＃ここで字下げ終わり］");
        assert!(diagnostics.is_empty());
        let mut paths = BTreeSet::new();
        image_paths(&book.chapters[0].blocks, &mut paths);
        assert_eq!(paths, BTreeSet::from(["g.png".into()]));
    }
    struct Fixture(std::path::PathBuf);
    impl Fixture {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "soraepub-image-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn reads_image_bytes_and_rejects_missing_or_unsupported_images() {
        let fixture = Fixture::new();
        std::fs::write(fixture.0.join("cat.png"), [1, 2, 3]).unwrap();
        let asset = load_asset(&fixture.0, "cat.png").unwrap();
        assert_eq!(asset.data, vec![1, 2, 3]);
        assert_eq!(asset.media_type, "image/png");
        assert!(load_asset(&fixture.0, "missing.png").is_err());
        std::fs::write(fixture.0.join("cat.txt"), "本文").unwrap();
        assert!(load_asset(&fixture.0, "cat.txt").is_err());
    }
    #[cfg(unix)]
    #[test]
    fn rejects_symlink_outside_image_folder() {
        let fixture = Fixture::new();
        let root = fixture.0.join("images");
        std::fs::create_dir(&root).unwrap();
        let outside = fixture.0.join("outside.png");
        std::fs::write(&outside, [1, 2, 3]).unwrap();
        std::os::unix::fs::symlink(outside, root.join("link.png")).unwrap();
        assert!(load_asset(&root, "link.png")
            .unwrap_err()
            .to_string()
            .contains("外部"));
    }
}
