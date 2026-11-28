use super::*;
use std::io::{Cursor, Read};

#[test]
fn documented_ocr_fixture_keeps_hierarchy_layout_and_literal_brackets() {
    let source = include_str!("../../../../tests/fixtures/ocr_markup.txt");
    let (book, diagnostics, lines) = import_aozora_with_lines("", source);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(book.chapters.len(), 1);
    assert_eq!(book.chapters[0].title, "原稿");
    assert_eq!(lines, vec![0, 1, 3, 6, 7, 9, 10]);
    let html = render_book_xhtml(&book).unwrap();
    assert!(html.contains("<rt>ほんぶん</rt>"));
    assert!(html.contains("《そのままの括弧》"));
    assert!(html.contains("class=\"paragraph-layout\""));
    assert!(html.contains("class=\"ground-aligned\""));
    let mut zip = zip::ZipArchive::new(Cursor::new(export_epub(&book).unwrap())).unwrap();
    let mut nav = String::new();
    zip.by_name("OEBPS/nav.xhtml")
        .unwrap()
        .read_to_string(&mut nav)
        .unwrap();
    assert_eq!(nav.matches("原稿</a>").count(), 1);
    assert!(nav.contains("原稿</a><ol>"));
    assert!(nav.contains("#section1\">第1節</a>"));
    assert!(nav.contains("#section2\">第2節</a>"));
}
