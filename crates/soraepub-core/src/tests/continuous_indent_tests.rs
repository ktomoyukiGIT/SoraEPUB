use super::*;

#[test]
fn omitted_endings_switch_width_and_hanging_indent_as_siblings() {
    let (book, diagnostics, lines) = import_aozora_with_lines(
        "",
        include_str!("../../../../tests/fixtures/continuous_indent.txt"),
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(lines, vec![1, 3, 5, 7]);
    let blocks = &book.chapters[0].blocks;
    assert_eq!(blocks.len(), 4);
    assert!(
        matches!(&blocks[0], Block::Structured(StructuredBlock::Indent { em: 2, blocks }) if blocks.len() == 1)
    );
    assert!(
        matches!(&blocks[1], Block::Structured(StructuredBlock::Indent { em: 4, blocks }) if blocks.len() == 1)
    );
    assert!(
        matches!(&blocks[2], Block::Structured(StructuredBlock::HangingIndent { first_em: 0, rest_em: 1, blocks }) if blocks.len() == 1)
    );
    assert!(matches!(&blocks[3], Block::Paragraph(p) if p.text == "通常本文へ戻る。"));
    for mode in [WritingMode::VerticalRl, WritingMode::HorizontalTb] {
        assert!(render_chapter_xhtml(&book.chapters[0], mode)
            .unwrap()
            .contains("通常本文へ戻る。"));
    }
    export_epub(&book).unwrap();
}

#[test]
fn every_explicit_end_keeps_legacy_nesting() {
    let (book, diagnostics) = import_aozora_text("", "［＃ここから2字下げ］\n外\n［＃ここから4字下げ］\n内\n［＃ここで字下げ終わり］\n外に戻る\n［＃ここで字下げ終わり］\n本文");
    assert!(diagnostics.is_empty());
    let Block::Structured(StructuredBlock::Indent { em: 2, blocks }) = &book.chapters[0].blocks[0]
    else {
        panic!("outer indent missing")
    };
    assert!(matches!(
        &blocks[1],
        Block::Structured(StructuredBlock::Indent { em: 4, .. })
    ));
    assert_eq!(blocks.len(), 3);
}

#[test]
fn run_inside_box_and_paired_outer_indent_keeps_its_parent() {
    let (book, diagnostics) = import_aozora_text("", "［＃ここから1字下げ］\n［＃ここから罫囲み］\n［＃ここから2字下げ］\n甲\n［＃ここから3字下げ］\n乙\n［＃ここで字下げ終わり］\n［＃ここで罫囲み終わり］\n［＃ここで字下げ終わり］");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let Block::Structured(StructuredBlock::Indent { em: 1, blocks }) = &book.chapters[0].blocks[0]
    else {
        panic!("outer indent missing")
    };
    let Block::Structured(StructuredBlock::Boxed { blocks }) = &blocks[0] else {
        panic!("box missing")
    };
    assert_eq!(blocks.len(), 2);
    assert!(matches!(
        &blocks[0],
        Block::Structured(StructuredBlock::Indent { em: 2, .. })
    ));
    assert!(matches!(
        &blocks[1],
        Block::Structured(StructuredBlock::Indent { em: 3, .. })
    ));
}

#[test]
fn missing_final_end_still_reports_last_start_in_original_bytes() {
    let source = "前😀\r\n［＃ここから２字下げ］\r\n甲\r\n［＃ここから４字下げ］\r\n乙";
    let (book, diagnostics, lines) = import_aozora_with_lines("", source);
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(
        diagnostics[0].byte_offset,
        source.find("［＃ここから４字下げ］").unwrap()
    );
    assert_eq!(lines, vec![0, 2, 4]);
    assert_eq!(book.chapters[0].blocks.len(), 3);
}

#[test]
fn invalid_width_is_retained_and_chapter_boundary_does_not_steal_endings() {
    let source =
        "［＃ここから2字下げ］\n甲\n［＃ここから65536字下げ］\n乙\n［＃ここで字下げ終わり］";
    let (book, diagnostics) = import_aozora_text("", source);
    assert_eq!(diagnostics.len(), 1);
    assert!(render_book_xhtml(&book)
        .unwrap()
        .contains("［＃ここから65536字下げ］"));
    let (_, diagnostics) = import_aozora_text("", "［＃ここから2字下げ］\n甲\n［＃章：次章］\n［＃ここから4字下げ］\n乙\n［＃ここで字下げ終わり］");
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].byte_offset, 0);
}

#[test]
fn image_in_a_switched_run_remains_required_and_page_center_closes_correctly() {
    let source = "［＃ページの左右中央］\n［＃ここから2字下げ］\n扉\n［＃ここから4字下げ］\n［＃挿絵（art.png）入る］\n［＃ここで字下げ終わり］\n［＃改ページ］\n本文";
    let (book, diagnostics) = import_aozora_text("", source);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let Block::Structured(StructuredBlock::PageCentered { blocks }) = &book.chapters[0].blocks[0]
    else {
        panic!("center missing")
    };
    assert_eq!(blocks.len(), 2);
    assert_eq!(
        export_epub(&book),
        Err(RenderError::MissingAsset("art.png".into()))
    );
}
