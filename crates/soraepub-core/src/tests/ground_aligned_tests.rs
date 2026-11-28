use super::*;
#[test]
fn block_is_end_placed_but_contents_keep_shared_start_edge() {
    let source =
        "前\n［＃ここから地付き揃え］\n長い行の本文\n短い行\n［＃ここで地付き揃え終わり］\n後";
    let (book, diagnostics, lines) = import_aozora_with_lines("", source);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(lines, vec![0, 2, 3, 5]);
    assert!(matches!(
        &book.chapters[0].blocks[1],
        Block::Structured(StructuredBlock::GroundAligned { .. })
    ));
    for mode in [WritingMode::VerticalRl, WritingMode::HorizontalTb] {
        let html = render_chapter_xhtml(&book.chapters[0], mode).unwrap();
        assert!(html.contains("<div class=\"ground-aligned\"><div class=\"ground-aligned-content\"><p>長い行の本文</p>\n<p>短い行</p>"));
        assert!(!html.contains("end-aligned"));
    }
    let json = serde_json::to_string(&book).unwrap();
    assert_eq!(serde_json::from_str::<Book>(&json).unwrap(), book);
}
#[test]
fn images_inside_ground_aligned_block_are_validated_and_packaged() {
    let (book, diagnostics) = import_aozora_text(
        "",
        "［＃ここから地付き揃え］\n［＃図（cat.png）入る］\n［＃ここで地付き揃え終わり］",
    );
    assert!(diagnostics.is_empty());
    assert_eq!(
        export_epub(&book),
        Err(RenderError::MissingAsset("cat.png".into()))
    );
    let bytes = export_epub_with_assets(
        &book,
        &[EpubAsset {
            path: "cat.png".into(),
            media_type: "image/png".into(),
            data: vec![1],
            cover: false,
        }],
    )
    .unwrap();
    assert!(!bytes.is_empty());
    let (_, diagnostics) = import_aozora_text(
        "",
        "［＃ここから地付き揃え］\n本文\n［＃ここで地付き終わり］",
    );
    assert_eq!(diagnostics.len(), 2);
}
