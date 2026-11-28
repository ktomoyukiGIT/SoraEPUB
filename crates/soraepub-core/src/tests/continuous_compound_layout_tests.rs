use super::*;

#[test]
fn compound_layout_switches_as_one_frame_with_no_accumulated_margins() {
    let source = "［＃ここから2字下げ］\n甲\n［＃ここから3字下げ、折り返して4字下げ、地から2字上げ］\n乙\n［＃ここから1字下げ］\n丙\n［＃ここで字下げ終わり］";
    let (book, diagnostics) = import_aozora_text("", source);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let blocks = &book.chapters[0].blocks;
    assert_eq!(blocks.len(), 3);
    assert!(
        matches!(&blocks[1], Block::Structured(StructuredBlock::ParagraphLayout { first_em: 3, rest_em: 4, end_em: 2, blocks, .. }) if blocks.len() == 1)
    );
    assert!(matches!(
        &blocks[2],
        Block::Structured(StructuredBlock::Indent { em: 1, .. })
    ));
}
