use super::*;
use std::io::{Cursor, Read};

#[test]
fn blank_metadata_has_required_values_without_inventing_author_or_body_title() {
    let (mut book, _) = import_aozora_text("  ", "原稿の本文。");
    book.identifier.clear();
    book.creator = " \n".into();
    let bytes = export_epub(&book).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut opf = String::new();
    archive
        .by_name("OEBPS/package.opf")
        .unwrap()
        .read_to_string(&mut opf)
        .unwrap();
    assert!(opf.contains("<dc:title id=\"title\">無題</dc:title>"));
    assert!(opf.contains("urn:soraepub:unassigned"));
    assert!(!opf.contains("dc:creator"));
    assert_eq!(book.title, "  ");
    assert!(book.identifier.is_empty());
    let xhtml = render_book_xhtml(&book).unwrap();
    assert!(!xhtml.contains("<h1>"));
    assert!(xhtml.contains("原稿の本文。"));
    assert!(xhtml.contains("<title>本文</title>"));
    let mut nav = String::new();
    archive
        .by_name("OEBPS/nav.xhtml")
        .unwrap()
        .read_to_string(&mut nav)
        .unwrap();
    assert!(nav.contains(">本文</a>"));
    book.creator = "著者<&>".into();
    let bytes = export_epub(&book).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    opf.clear();
    archive
        .by_name("OEBPS/package.opf")
        .unwrap()
        .read_to_string(&mut opf)
        .unwrap();
    assert!(opf.contains("<dc:creator id=\"creator\">著者&lt;&amp;&gt;</dc:creator>"));
}
