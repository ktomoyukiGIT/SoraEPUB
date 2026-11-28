use super::*;
#[test]
fn nested_indents_and_illustrations_reach_xhtml() {
    let (book, diagnostics) = import_aozora_text("題", "［＃ここから2字下げ］\r\n外側\r\n［＃ここから1字下げ］\r\n［＃挿絵（art/cat.png）入る］\r\n［＃ここで字下げ終わり］\r\n［＃ここで字下げ終わり］\r\n末尾");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(book.chapters[0].blocks.len(), 2);
    let html = render_chapter_xhtml(&book.chapters[0], WritingMode::HorizontalTb).unwrap();
    assert!(html.contains("margin-inline-start:2em"));
    assert!(!html.contains("margin-inline-start:1em"));
    assert!(html.contains("illustration-page"));
    assert!(html.contains("../images/art/cat.png"));
    assert!(html.ends_with("<p>末尾</p>\n</section></body></html>"));
    assert_eq!(
        export_epub(&book),
        Err(RenderError::MissingAsset("art/cat.png".into()))
    );
}
#[test]
fn malformed_layout_is_diagnosed_without_losing_body() {
    let source = "先頭\n［＃ここから2字下げ］\n本文\n［＃挿絵（../cat.png）入る］";
    let (book, diagnostics) = import_aozora_text("題", source);
    assert_eq!(diagnostics.len(), 2);
    assert_eq!(diagnostics[0].byte_offset, "先頭\n".len());
    let html = render_chapter_xhtml(&book.chapters[0], WritingMode::VerticalRl).unwrap();
    assert!(html.contains("本文"));
    assert!(html.contains("［＃挿絵（../cat.png）入る］"));
    let (book, diagnostics) = import_aozora_text("題", "［＃ここで字下げ終わり］");
    assert_eq!(diagnostics.len(), 1);
    assert!(matches!(&book.chapters[0].blocks[0], Block::Paragraph(_)));
}
