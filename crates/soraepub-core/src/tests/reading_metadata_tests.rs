use super::*;
#[test]
fn title_and_creator_readings_are_optional_escaped_and_refine_the_correct_ids() {
    let book = Book {
        title_reading: "ほん<&>".into(),
        creator: "著者".into(),
        creator_reading: "ちょしゃ".into(),
        ..Book::default()
    };
    use std::io::Read;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(export_epub(&book).unwrap())).unwrap();
    let mut opf = String::new();
    zip.by_name("OEBPS/package.opf")
        .unwrap()
        .read_to_string(&mut opf)
        .unwrap();
    assert!(opf.contains("refines=\"#title\" property=\"file-as\">ほん&lt;&amp;&gt;</meta>"));
    assert!(opf.contains("refines=\"#creator\" property=\"file-as\">ちょしゃ</meta>"));
}
