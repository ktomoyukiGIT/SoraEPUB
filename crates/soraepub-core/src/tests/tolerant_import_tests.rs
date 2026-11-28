use super::*;
#[test]
fn form_feed_becomes_page_break_and_offsets_remain_original() {
    let source = "前\u{c}後\n猫［＃未知］";
    let (book, diagnostics, lines) = import_aozora_with_lines("", source);
    assert_eq!(lines, vec![0, 0, 0, 1]);
    assert_eq!(
        book.chapters[0].blocks[1],
        StructuredBlock::PageBreak.into()
    );
    assert_eq!(diagnostics[0].byte_offset, "前\u{c}後\n猫".len());
    let html = render_chapter_xhtml(&book.chapters[0], WritingMode::VerticalRl).unwrap();
    assert!(!html.contains('\u{c}'));
    assert!(!html.contains("<h1>"));
    assert!(html.contains("page-break"));
}
#[test]
fn invalid_xml_characters_are_replaced_in_text_metadata_and_ruby() {
    let (book, diagnostics) = import_aozora_text("題\0", "｜猫\0《ね\u{b}こ》");
    assert_eq!(diagnostics.len(), 2);
    let html = render_chapter_xhtml(&book.chapters[0], WritingMode::VerticalRl).unwrap();
    assert!(!html.contains('\0'));
    assert!(!html.contains('\u{b}'));
    assert!(html.contains('\u{fffd}'));
    // 直接構築した文書やメタデータもエスケープ時に保護する。
    assert_eq!(escape_html("\u{ffff}\u{fffe}\t"), "\u{fffd}\u{fffd}\t");
}
#[test]
fn multiline_decorations_preserve_lines_and_close_at_correct_offset() {
    let source = "［＃ここから太字］\n前\n猫《ねこ》［＃太字終わり］後\n\n末尾";
    let (book, diagnostics, lines) = import_aozora_with_lines("", source);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(lines, vec![1, 2, 3, 4]);
    let html = render_chapter_xhtml(&book.chapters[0], WritingMode::HorizontalTb).unwrap();
    assert!(html.contains("<span class=\"bold\">前</span>"));
    assert!(html.contains("</ruby>後</p>"));
    assert!(html.contains("<p></p>"));
    assert!(html.contains("<p>末尾</p>"));
}
#[test]
fn headings_fullwidth_indent_illustration_and_page_variants() {
    let source = "題［＃「題」は大見出し］\n［＃中見出し］節［＃中見出し終わり］\n［＃ここから小見出し］\n小節\n［＃ここで小見出し終わり］\n［＃ここから２字下げ］\n［＃（art/cat.png、横100×縦100）入る］\n［＃ここで字下げ終わり］\n［＃改丁］\n［＃改見開き］";
    let (book, diagnostics, lines) = import_aozora_with_lines("", source);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(lines, vec![0, 1, 3, 6, 8, 9]);
    let html = render_chapter_xhtml(&book.chapters[0], WritingMode::VerticalRl).unwrap();
    assert!(html.contains("<h2>題</h2>"));
    assert!(html.contains("<h3 id=\"toc-middle-1\">節</h3>"));
    assert!(html.contains("<h4>小節</h4>"));
    assert!(!html.contains("margin-inline-start:2em"));
    assert!(html.contains("illustration-page"));
    assert!(html.contains("../images/art/cat.png"));
    assert_eq!(html.matches("class=\"page-break\"").count(), 2);
}
#[test]
fn one_line_indent_does_not_affect_following_line_or_inject_title() {
    let (book, diagnostics, lines) =
        import_aozora_with_lines("書誌のみ", "［＃２字下げ］本文\n次行");
    assert!(diagnostics.is_empty());
    assert_eq!(lines, vec![0, 1]);
    assert!(matches!(
        &book.chapters[0].blocks[0],
        Block::Structured(StructuredBlock::Indent { em: 2, .. })
    ));
    assert!(matches!(&book.chapters[0].blocks[1], Block::Paragraph(_)));
    let html = render_chapter_xhtml(&book.chapters[0], WritingMode::HorizontalTb).unwrap();
    assert!(!html.contains("<h1>"));
    assert_eq!(html.matches("書誌のみ").count(), 1); // headのtitleだけ
}
#[test]
fn unclosed_multiline_notes_are_diagnosed_and_unknown_notes_remain() {
    let (book, diagnostics) = import_aozora_text("", "［＃ここから太字］\n本文［＃未知］");
    assert_eq!(diagnostics.len(), 2);
    assert!(
        render_chapter_xhtml(&book.chapters[0], WritingMode::VerticalRl)
            .unwrap()
            .contains("［＃未知］")
    );
}
