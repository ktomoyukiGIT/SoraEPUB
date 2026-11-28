use super::*;
#[test]
fn crossing_ranges_are_both_retained() {
    let b = TextBlock {
        text: "青空文庫です".into(),
        ranges: vec![
            DecorationRange {
                start: 0,
                end: 3,
                kind: DecorationKind::Emphasis,
                value: None,
                side: None,
            },
            DecorationRange {
                start: 1,
                end: 4,
                kind: DecorationKind::Underline,
                value: None,
                side: None,
            },
        ],
    };
    let html = render_text_block(&b).unwrap();
    assert!(html.contains("class=\"emphasis\">青"));
    assert!(html.contains("class=\"emphasis underline\">空文"));
    assert!(html.contains("class=\"underline\">庫"));
}
#[test]
fn rejects_out_of_bounds_ranges() {
    let b = TextBlock {
        text: "猫".into(),
        ranges: vec![DecorationRange {
            start: 0,
            end: 2,
            kind: DecorationKind::Bold,
            value: None,
            side: None,
        }],
    };
    assert!(matches!(
        render_text_block(&b),
        Err(RenderError::InvalidRange { .. })
    ));
}
#[test]
fn escapes_html() {
    let b = TextBlock {
        text: "<script>&".into(),
        ranges: vec![],
    };
    assert_eq!(render_text_block(&b).unwrap(), "&lt;script&gt;&amp;");
}
#[test]
fn emits_vertical_and_horizontal_modes() {
    let c = Chapter {
        id: "c1".into(),
        title: "章".into(),
        blocks: vec![],
    };
    assert!(render_chapter_xhtml(&c, WritingMode::VerticalRl)
        .unwrap()
        .contains("vertical-rl"));
    assert!(render_chapter_xhtml(&c, WritingMode::HorizontalTb)
        .unwrap()
        .contains("horizontal-tb"));
}
#[test]
fn epub_contains_required_files_and_mimetype() {
    let b = Book {
        notes: Vec::new(),
        metadata: metadata::Metadata::default(),
        title: "試験".into(),
        creator: "著者".into(),
        language: "ja".into(),
        identifier: "urn:test".into(),
        chapters: vec![Chapter {
            id: "c1".into(),
            title: "第一章".into(),
            blocks: vec![TextBlock {
                text: "本文".into(),
                ranges: vec![],
            }
            .into()],
        }],
        writing_mode: WritingMode::VerticalRl,
        title_reading: String::new(),
        creator_reading: String::new(),
        publisher: String::new(),
        date: String::new(),
        description: String::new(),
    };
    let bytes = export_epub(&b).unwrap();
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    assert_eq!(z.by_index(0).unwrap().name(), "mimetype");
    assert!(z.by_name("OEBPS/package.opf").is_ok());
    assert!(z.by_name("OEBPS/nav.xhtml").is_ok());
}
#[test]
fn ruby_is_position_based_not_text_replace() {
    let block = TextBlock {
        text: "青空と青空".into(),
        ranges: vec![
            DecorationRange {
                start: 3,
                end: 5,
                kind: DecorationKind::Ruby,
                value: Some("あおぞら".into()),
                side: None,
            },
            DecorationRange {
                start: 4,
                end: 5,
                kind: DecorationKind::Emphasis,
                value: None,
                side: None,
            },
        ],
    };
    let result = render_text_block(&block).unwrap();
    assert!(result.starts_with("青空と<ruby>"));
    assert!(result.contains("<rt>あおぞら</rt></ruby>"));
    assert!(result.contains("<span class=\"emphasis\">空</span>"));
}
#[test]
fn overlapping_ruby_is_rejected() {
    let b = TextBlock {
        text: "青空文庫".into(),
        ranges: vec![
            DecorationRange {
                start: 0,
                end: 2,
                kind: DecorationKind::Ruby,
                value: Some("a".into()),
                side: None,
            },
            DecorationRange {
                start: 1,
                end: 4,
                kind: DecorationKind::Ruby,
                value: Some("b".into()),
                side: None,
            },
        ],
    };
    assert!(matches!(
        render_text_block(&b),
        Err(RenderError::OverlappingRuby { .. })
    ));
}
#[test]
fn explicit_implicit_ruby_and_overlapping_aozora_notes() {
    let p = parse_aozora_line(
        "｜青空《あおぞら》と漢字《かんじ》［＃「青空」に傍点］［＃「青空と漢字」に傍線］",
    );
    assert_eq!(p.block.text, "青空と漢字");
    assert_eq!(p.block.ranges.len(), 4);
    assert!(p.diagnostics.is_empty(), "{:?}", p.diagnostics);
    let html = render_text_block(&p.block).unwrap();
    assert!(html.contains("<rt>あおぞら</rt>"));
    assert!(html.contains("class=\"emphasis underline\""));
}
#[test]
fn paired_notes_and_unknown_source_preserved() {
    let p = parse_aozora_line("前［＃ここから太字］本文［＃太字終わり］後［＃未知の注記］");
    assert_eq!(p.block.ranges.len(), 1);
    assert_eq!(p.block.ranges[0].start, 1);
    assert_eq!(p.block.ranges[0].end, 3);
    assert!(p.block.text.contains("［＃未知の注記］"));
    assert_eq!(p.diagnostics.len(), 1);
}
#[test]
fn epub_includes_cover_and_images() {
    let b = Book::default();
    let assets = [EpubAsset {
        path: "cover.png".into(),
        media_type: "image/png".into(),
        data: vec![137, 80, 78, 71],
        cover: true,
    }];
    let bytes = export_epub_with_assets(&b, &assets).unwrap();
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    assert!(z.by_name("OEBPS/images/cover.png").is_ok());
    let mut opf = String::new();
    std::io::Read::read_to_string(&mut z.by_name("OEBPS/package.opf").unwrap(), &mut opf).unwrap();
    assert!(opf.contains("properties=\"cover-image\""));
    assert!(matches!(
        export_epub_with_assets(
            &b,
            &[EpubAsset {
                path: "../evil.png".into(),
                media_type: "image/png".into(),
                data: vec![],
                cover: false
            }]
        ),
        Err(RenderError::InvalidAssetPath(_))
    ));
}
#[test]
fn import_preserves_unicode_and_document_offsets() {
    let (b, diags) = import_aozora_text("題", "日本語\n猫［＃未知］\n");
    assert_eq!(b.chapters[0].blocks.len(), 2);
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].byte_offset, "日本語\n猫".len());
}
