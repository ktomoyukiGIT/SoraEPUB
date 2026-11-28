use super::*;

#[test]
fn center_page_wraps_heading_and_indent_until_page_break() {
    let source = "［＃ページの左右中央］\n［＃３字下げ］扉［＃中見出し］\n［＃ここから2字下げ］\n献辞。\n［＃ここで字下げ終わり］\n［＃改丁］\n通常本文。";
    let (book, diagnostics, lines) = import_aozora_with_lines("", source);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(lines, vec![1, 3, 5, 6]);
    assert!(
        matches!(&book.chapters[0].blocks[0], Block::Structured(StructuredBlock::PageCentered { blocks }) if blocks.len() == 2)
    );
    assert!(matches!(
        &book.chapters[0].blocks[1],
        Block::Structured(StructuredBlock::PageBreak)
    ));
    assert!(matches!(&book.chapters[0].blocks[2], Block::Paragraph(p) if p.text == "通常本文。"));
    for mode in [WritingMode::VerticalRl, WritingMode::HorizontalTb] {
        let html = render_chapter_xhtml(&book.chapters[0], mode).unwrap();
        assert!(html.contains("class=\"page-centered\""));
        assert!(html.contains("<h3 id=\"toc-middle-1\">扉</h3>"));
    }
    let json = serde_json::to_string(&book).unwrap();
    assert!(json.contains("page_centered"));
    assert_eq!(serde_json::from_str::<Book>(&json).unwrap(), book);
}

#[test]
fn center_ends_at_form_feed_chapter_and_document_end_without_fake_end_note() {
    for boundary in [
        "\u{c}",
        "\n［＃改ページ］\n",
        "\n［＃改見開き］\n",
        "\n［＃章：次章］\n",
    ] {
        let source = format!("［＃ページの左右中央］\n扉{boundary}通常本文。");
        let (book, diagnostics) = import_aozora_text("", &source);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Block::Structured(StructuredBlock::PageCentered { blocks }) =
            &book.chapters[0].blocks[0]
        else {
            panic!("center missing")
        };
        assert_eq!(blocks.len(), 1);
    }
    let (_, diagnostics) = import_aozora_text("", "［＃ページの左右中央］\n扉");
    assert!(diagnostics.is_empty());
}

#[test]
fn page_boundary_diagnoses_unclosed_inner_layout_and_nested_center_is_retained() {
    let (_, diagnostics) = import_aozora_text(
        "",
        "［＃ページの左右中央］\n［＃ここから2字下げ］\n扉\n［＃改ページ］\n本文",
    );
    assert_eq!(diagnostics.len(), 1);
    let (book, diagnostics) = import_aozora_text(
        "",
        "［＃ここから2字下げ］\n［＃ページの左右中央］\n本文\n［＃ここで字下げ終わり］",
    );
    assert_eq!(diagnostics.len(), 1);
    assert!(render_book_xhtml(&book)
        .unwrap()
        .contains("［＃ページの左右中央］"));
}

#[test]
fn images_inside_center_remain_required_for_export() {
    let (book, diagnostics) = import_aozora_text(
        "",
        "［＃ページの左右中央］\n［＃挿絵（art.gif）入る：説明］\n［＃改ページ］",
    );
    assert!(diagnostics.is_empty());
    assert_eq!(
        export_epub(&book),
        Err(RenderError::MissingAsset("art.gif".into()))
    );
}
