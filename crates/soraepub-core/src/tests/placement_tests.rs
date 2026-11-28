use super::*;
#[test]
fn end_alignment_and_hanging_indent_keep_original_lines() {
    let source="［＃地付き］署名\n［＃地から２字上げ］日付\n［＃ここから改行天付き、折り返して３字下げ］\n項目《こうもく》の本文\n［＃ここで字下げ終わり］\n普通";
    let (book, diagnostics, lines) = import_aozora_with_lines("", source);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(lines, vec![0, 1, 3, 5]);
    for mode in [WritingMode::VerticalRl, WritingMode::HorizontalTb] {
        let html = render_chapter_xhtml(&book.chapters[0], mode).unwrap();
        assert!(html.contains("padding-inline-end:0em"));
        assert!(html.contains("padding-inline-end:2em"));
        assert!(html.contains("padding-inline-start:3em;--first-indent:-3em"));
        assert!(html.contains("<rt>こうもく</rt>"));
        assert!(html.contains("<p>普通</p>"));
        assert!(!html.contains("［＃"));
    }
}
#[test]
fn placement_containers_validate_assets_and_close_in_order() {
    let source="［＃ここから２字下げ］\n［＃ここから地から３字上げ］\n［＃挿絵（cat.png）入る］\n［＃ここで字上げ終わり］\n［＃ここで字下げ終わり］";
    let (book, diagnostics, lines) = import_aozora_with_lines("", source);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(lines, vec![2]);
    assert_eq!(
        export_epub(&book),
        Err(RenderError::MissingAsset("cat.png".into()))
    );
    let bytes = export_epub_with_assets(
        &book,
        &[EpubAsset {
            path: "cat.png".into(),
            media_type: "image/png".into(),
            data: vec![1, 2],
            cover: false,
        }],
    )
    .unwrap();
    assert!(!bytes.is_empty());
    let json = serde_json::to_string(&book).unwrap();
    assert_eq!(serde_json::from_str::<Book>(&json).unwrap(), book);
    let (_, diagnostics) =
        import_aozora_text("", "［＃ここから地付き］\n本文\n［＃ここで字下げ終わり］");
    assert_eq!(diagnostics.len(), 2); // 対応のない終了を保持し、未終了の地付きも診断
}
#[test]
fn hanging_indent_supports_first_and_wrapped_offsets_and_rejects_bad_numbers() {
    let (book, diagnostics) = import_aozora_text(
        "",
        "［＃ここから２字下げ、折り返して１字下げ］\n本文\n［＃ここで字下げ終わり］",
    );
    assert!(diagnostics.is_empty());
    let html = render_book_xhtml(&book).unwrap();
    assert!(html.contains("padding-inline-start:1em;--first-indent:1em"));
    let (book, diagnostics) = import_aozora_text("", "［＃地から999999字上げ］本文");
    assert_eq!(diagnostics.len(), 1);
    assert!(render_book_xhtml(&book).unwrap().contains("999999"));
}
