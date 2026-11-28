use super::*;
use std::io::Read;

fn text(s: &str) -> TextBlock {
    TextBlock {
        text: s.into(),
        ranges: vec![],
    }
}
fn chapter() -> Chapter {
    Chapter {
        id: "c1".into(),
        title: "章<&".into(),
        blocks: vec![
            StructuredBlock::Heading {
                level: 2,
                group: None,
                content: parse_aozora_line("猫《ねこ》").block,
            }
            .into(),
            StructuredBlock::Indent {
                em: 2,
                blocks: vec![
                    text("本文<&").into(),
                    StructuredBlock::Illustration {
                        path: "art/cat.png".into(),
                        alt: "猫<&".into(),
                        caption: Some("挿絵<&".into()),
                    }
                    .into(),
                ],
            }
            .into(),
            StructuredBlock::PageBreak.into(),
        ],
    }
}
#[test]
fn old_json_and_structured_json_round_trip() {
    let old = r#"{"id":"c","title":"旧章","blocks":[{"text":"本文","ranges":[]}]}"#;
    let ch: Chapter = serde_json::from_str(old).unwrap();
    assert_eq!(ch.blocks, vec![text("本文").into()]);
    let ch = chapter();
    assert_eq!(
        serde_json::from_str::<Chapter>(&serde_json::to_string(&ch).unwrap()).unwrap(),
        ch
    );
    assert!(serde_json::from_str::<Block>(r#"{"type":"unknown"}"#).is_err());
}
#[test]
fn preview_and_epub_share_structural_content() {
    let chapter = chapter();
    let preview = render_chapter_xhtml(&chapter, WritingMode::VerticalRl).unwrap();
    assert!(preview.contains("<h2><ruby>猫<rt>ねこ</rt></ruby></h2>"));
    assert!(preview.contains("margin-inline-start:2em"));
    assert!(preview.contains("本文&lt;&amp;"));
    assert!(preview.contains("../images/art/cat.png"));
    assert!(preview.contains("<figcaption>挿絵&lt;&amp;</figcaption>"));
    assert!(preview.contains("class=\"page-break redundant-page-break\""));
    let book = Book {
        chapters: vec![
            chapter.clone(),
            Chapter {
                id: "c2".into(),
                title: "次章".into(),
                blocks: vec![],
            },
        ],
        ..Book::default()
    };
    assert_eq!(
        export_epub(&book),
        Err(RenderError::MissingAsset("art/cat.png".into()))
    );
    let bytes = export_epub_with_assets(
        &book,
        &[EpubAsset {
            path: "art/cat.png".into(),
            media_type: "image/png".into(),
            data: vec![1, 2, 3],
            cover: false,
        }],
    )
    .unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    assert_eq!(
        zip.by_index(0).unwrap().compression(),
        CompressionMethod::Stored
    );
    let mut content = String::new();
    zip.by_name("OEBPS/text/chapter1.xhtml")
        .unwrap()
        .read_to_string(&mut content)
        .unwrap();
    assert!(preview.contains("illustration-page"));
    assert!(!content.contains("../images/art/cat.png"));
    let image_doc = {
        let mut s = String::new();
        zip.by_name("OEBPS/text/chapter1-part2.xhtml")
            .unwrap()
            .read_to_string(&mut s)
            .unwrap();
        s
    };
    assert!(
        image_doc.contains("../images/art/cat.png")
            && image_doc.contains("body class=\"horizontal-tb image-document\"")
    );
    content.clear();
    zip.by_name("OEBPS/nav.xhtml")
        .unwrap()
        .read_to_string(&mut content)
        .unwrap();
    assert!(content.contains("text/chapter2.xhtml"));
    assert!(zip.by_name("OEBPS/images/art/cat.png").is_ok());
}
#[test]
fn rejects_invalid_structure_and_paths() {
    assert_eq!(
        render_block(
            &StructuredBlock::Heading {
                level: 1,
                group: None,
                content: text("題")
            }
            .into()
        ),
        Err(RenderError::InvalidHeadingLevel(1))
    );
    assert!(matches!(
        render_block(
            &StructuredBlock::Illustration {
                path: "../cat.png".into(),
                alt: String::new(),
                caption: None
            }
            .into()
        ),
        Err(RenderError::InvalidAssetPath(_))
    ));
}
#[test]
fn imports_basic_heading_and_page_break_with_crlf_offsets() {
    let (book, diagnostics) = import_aozora_text(
        "題",
        "猫《ねこ》［＃大見出し］\r\n［＃改ページ］\r\n猫［＃未知］",
    );
    assert!(matches!(
        &book.chapters[0].blocks[0],
        Block::Structured(StructuredBlock::Heading { level: 2, .. })
    ));
    assert_eq!(
        book.chapters[0].blocks[1],
        StructuredBlock::PageBreak.into()
    );
    assert_eq!(
        diagnostics[0].byte_offset,
        "猫《ねこ》［＃大見出し］\r\n［＃改ページ］\r\n猫".len()
    );
}
