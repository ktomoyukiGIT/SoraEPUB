use super::*;

#[test]
fn separate_runs_do_not_capture_normal_paragraphs_or_add_widths() {
    let source = "［＃ここから4字下げ］\n甲\n［＃ここから2字下げ］\n乙\n［＃ここから0字下げ］\n丙\n［＃ここで字下げ終わり］\n通常\n［＃ここから1字下げ］\n丁\n［＃ここから3字下げ］\n戊\n［＃ここで字下げ終わり］";
    let (book, diagnostics) = import_aozora_text("", source);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let blocks = &book.chapters[0].blocks;
    assert_eq!(blocks.len(), 6);
    assert!(matches!(
        &blocks[0],
        Block::Structured(StructuredBlock::Indent { em: 4, .. })
    ));
    assert!(matches!(
        &blocks[1],
        Block::Structured(StructuredBlock::Indent { em: 2, .. })
    ));
    assert!(matches!(
        &blocks[2],
        Block::Structured(StructuredBlock::Indent { em: 0, .. })
    ));
    assert!(matches!(&blocks[3], Block::Paragraph(p) if p.text == "通常"));
    assert!(matches!(
        &blocks[4],
        Block::Structured(StructuredBlock::Indent { em: 1, .. })
    ));
    assert!(matches!(
        &blocks[5],
        Block::Structured(StructuredBlock::Indent { em: 3, .. })
    ));
}

#[test]
fn partial_pairing_keeps_the_matched_inner_structure() {
    let source = "［＃ここから1字下げ］\n甲\n［＃ここから2字下げ］\n乙\n［＃ここから3字下げ］\n丙\n［＃ここで字下げ終わり］\n［＃ここで字下げ終わり］";
    let (book, diagnostics) = import_aozora_text("", source);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let blocks = &book.chapters[0].blocks;
    assert_eq!(blocks.len(), 2);
    assert!(matches!(
        &blocks[0],
        Block::Structured(StructuredBlock::Indent { em: 1, .. })
    ));
    let Block::Structured(StructuredBlock::Indent { em: 2, blocks }) = &blocks[1] else {
        panic!("paired block missing")
    };
    assert!(matches!(
        &blocks[1],
        Block::Structured(StructuredBlock::Indent { em: 3, .. })
    ));
}
