use super::*;
use std::io::Read;
fn archive_text(zip: &mut zip::ZipArchive<Cursor<Vec<u8>>>, path: &str) -> String {
    let mut text = String::new();
    zip.by_name(path)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}
#[test]
fn chapters_sections_and_title_page_create_nested_resolvable_toc() {
    let source="前書き\n［＃章：第一章／第一節］\n一節の本文\n［＃章：第一章／第二節］\n二節の本文\n［＃章扉（door.jpg）：第二章］\n次章の本文\n［＃章：第二章／節／項］\n末尾";
    let (book, diagnostics, lines) = import_aozora_with_lines("書誌", source);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(book.chapters.len(), 3);
    assert_eq!(book.chapters[1].title, "第一章");
    assert_eq!(book.chapters[2].title, "第二章");
    assert_eq!(lines, (0..9).collect::<Vec<_>>());
    let preview = render_book_xhtml(&book).unwrap();
    assert!(preview.contains("一節の本文") && preview.contains("末尾"));
    assert!(preview.contains("class=\"chapter-title-page\""));
    assert!(!preview.contains("<h1>"));
    assert_eq!(
        export_epub(&book),
        Err(RenderError::MissingAsset("door.jpg".into()))
    );
    let bytes = export_epub_with_assets(
        &book,
        &[EpubAsset {
            path: "door.jpg".into(),
            media_type: "image/jpeg".into(),
            data: vec![1, 2],
            cover: false,
        }],
    )
    .unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let nav = archive_text(&mut zip, "OEBPS/nav.xhtml");
    assert!(nav.contains("<li><a href=\"text/chapter2.xhtml#section1\">第一章</a><ol>"));
    assert!(nav.contains("第二節</a>"));
    assert!(nav.contains("text/chapter3-part2.xhtml#section4"));
    assert!(nav.contains("項</a>"));
    let ch = archive_text(&mut zip, "OEBPS/text/chapter3.xhtml");
    assert!(ch.contains("id=\"section3\""));
    let after = archive_text(&mut zip, "OEBPS/text/chapter3-part2.xhtml");
    assert!(after.contains("id=\"section4\""));
    assert!(ch.contains("../images/door.jpg"));
    assert!(!archive_text(&mut zip, "OEBPS/package.opf").contains("cover-image"));
}
#[test]
fn invalid_section_notes_remain_and_scopes_close_with_diagnostics() {
    let (book, diagnostics, _)=import_aozora_with_lines("", "［＃章：章／］\n［＃章扉（../bad.jpg）：章］\n［＃ここから2字下げ］\n本文\n［＃章：次章］\n次");
    assert_eq!(diagnostics.len(), 3, "{diagnostics:?}");
    assert_eq!(book.chapters.len(), 2);
    let html = render_book_xhtml(&book).unwrap();
    assert!(html.contains("［＃章：章／］") && html.contains("本文") && html.contains("次"));
}
#[test]
fn doubled_brackets_are_visible_literals_while_ruby_still_works() {
    let parsed = parse_aozora_line("漢字《《そのまま》》と猫《ねこ》、空の括弧《《》》");
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(parsed.block.text, "漢字《そのまま》と猫、空の括弧《》");
    assert_eq!(parsed.block.ranges.len(), 1);
    assert_eq!(parsed.block.ranges[0].start, 9);
    let html = render_text_block(&parsed.block).unwrap();
    assert!(html.contains("漢字《そのまま》"));
    assert!(html.contains("<ruby>猫<rt>ねこ</rt></ruby>"));
    let literal = parse_aozora_line("｜《《<本文>》》");
    assert!(literal.diagnostics.is_empty());
    assert_eq!(literal.block.text, "｜《<本文>》");
    assert_eq!(
        render_text_block(&literal.block).unwrap(),
        "｜《&lt;本文&gt;》"
    );
}
