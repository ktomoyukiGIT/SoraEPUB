use super::*;
#[test]
fn target_wa_annotations_and_size_ranges_render_without_notes() {
    let parsed = parse_aozora_line("猫［＃「猫」は太字］と空［＃「空」は２段階大きな文字］");
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let html = render_text_block(&parsed.block).unwrap();
    assert!(html.contains("class=\"bold\">猫"));
    assert!(html.contains("size-large-2"));
    assert!(!html.contains("［＃"));
}
#[test]
fn sizes_and_gothic_span_multiple_lines_and_unsupported_sizes_remain() {
    let (book, diagnostics) = import_aozora_text("", "［＃ここから２段階小さな文字］\n小さい\n［＃ここで小さな文字終わり］\n普通\n字［＃「字」はゴシック］");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let html = render_chapter_xhtml(&book.chapters[0], WritingMode::VerticalRl).unwrap();
    assert!(html.contains("size-small-2"));
    assert!(html.contains("<p>普通</p>"));
    assert!(html.contains("class=\"gothic\">字"));
    let parsed = parse_aozora_line("字［＃「字」は９段階大きな文字］");
    assert_eq!(parsed.diagnostics.len(), 1);
    assert!(parsed.block.text.contains("９段階"));
}
#[test]
fn combined_indent_and_target_heading_is_resolved() {
    let (book, diagnostics, lines) =
        import_aozora_with_lines("", "［＃３字下げ］節［＃「節」は中見出し］");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(lines, vec![0]);
    let html = render_chapter_xhtml(&book.chapters[0], WritingMode::VerticalRl).unwrap();
    assert!(html.contains("<h3 id=\"toc-middle-1\">節</h3>"));
    assert!(html.contains("margin-inline-start:3em"));
}
#[test]
fn figure_notes_and_inline_img_tags_keep_source_lines_and_surrounding_text() {
    let (book, diagnostics, lines) = import_aozora_with_lines(
        "",
        "前<img alt='猫' src=\"art/cat.png\" />後\n［＃図（map.png）入る］\n末尾",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(lines, vec![0, 0, 0, 1, 2]);
    let html = render_chapter_xhtml(&book.chapters[0], WritingMode::HorizontalTb).unwrap();
    assert!(html.contains("<p>前</p>"));
    assert!(html.contains("<p>後</p>"));
    assert!(html.contains("../images/art/cat.png\" alt=\"猫\""));
    assert!(html.contains("../images/map.png"));
    assert_eq!(
        export_epub(&book),
        Err(RenderError::MissingAsset("art/cat.png".into()))
    );
    assert!(illustration("<img src='../a.png'>").is_none());
    assert!(illustration("<img src='https://example.com/a.png'>").is_none());
}
