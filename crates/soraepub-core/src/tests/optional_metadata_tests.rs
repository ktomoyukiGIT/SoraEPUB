use super::*;
use std::io::{Cursor, Read};

#[test]
fn explicit_accessibility_changes_only_opf_and_preserves_manuscript() {
    for mode in [WritingMode::VerticalRl, WritingMode::HorizontalTb] {
        let (mut book, _) = import_aozora_text(
            "題",
            "［＃章：第一章］\n山《やま》と本文。\n［＃改ページ］\n続き。",
        );
        book.writing_mode = mode;
        let before = export_epub(&book).unwrap();
        let chapters = book.chapters.clone();
        book.metadata.accessibility = serde_json::from_value(serde_json::json!({"access_modes":["textual"],"sufficient_modes":[["textual"]],"features":["tableOfContents"],"hazards":["unknown"],"summary":"危険要因は未確認。<&"})).unwrap();
        let original = book.clone();
        let after = export_epub(&book).unwrap();
        assert_eq!(book, original);
        assert_eq!(book.chapters, chapters);
        let mut a = zip::ZipArchive::new(Cursor::new(before)).unwrap();
        let mut b = zip::ZipArchive::new(Cursor::new(after)).unwrap();
        assert_eq!(a.len(), b.len());
        for i in 0..a.len() {
            let mut entry = a.by_index(i).unwrap();
            let mut other = b.by_name(entry.name()).unwrap();
            let mut old = Vec::new();
            let mut new = Vec::new();
            entry.read_to_end(&mut old).unwrap();
            other.read_to_end(&mut new).unwrap();
            if entry.name() == "OEBPS/package.opf" {
                let old = String::from_utf8(old).unwrap();
                let new = String::from_utf8(new).unwrap();
                assert!(!old.contains("schema:access"));
                assert!(new.contains("危険要因は未確認。&lt;&amp;"));
                assert!(!new.contains("conformsTo"));
                assert!(!new.contains("certifiedBy"));
                assert_eq!(new.matches("<meta property=\"schema:access").count(), 5);
            } else {
                assert_eq!(old, new, "{}", entry.name());
            }
        }
    }
}

#[test]
fn epub_documents_keep_language_roles_and_manuscript_without_claiming_conformance() {
    for mode in [WritingMode::VerticalRl, WritingMode::HorizontalTb] {
        let source = "本文。山《やま》。";
        let (mut book, diagnostics) = import_aozora_text("題", source);
        assert!(diagnostics.is_empty());
        book.writing_mode = mode;
        book.metadata.languages = vec!["en-GB".into(), "ja".into()];
        book.metadata.colophon.enabled = true;
        let original = book.clone();
        let bytes = export_epub(&book).unwrap();
        assert_eq!(book, original);
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            if !entry.name().ends_with(".xhtml") {
                continue;
            }
            let name = entry.name().to_owned();
            let mut text = String::new();
            entry.read_to_string(&mut text).unwrap();
            assert!(text.contains("xml:lang=\"en-GB\" lang=\"en-GB\""), "{name}");
            if name == "OEBPS/nav.xhtml" {
                assert!(text.contains("role=\"doc-toc\""));
                assert!(text.contains("<h1>目次</h1>"));
                assert!(text.contains("text/chapter1.xhtml"));
            } else {
                assert!(text.contains("epub:type=\"chapter\" role=\"doc-chapter\""));
                if name.ends_with("colophon.xhtml") {
                    assert!(text.contains("epub:type=\"colophon\" role=\"doc-colophon\""));
                } else {
                    assert!(text.contains("本文。<ruby>山<rt>やま</rt></ruby>。"));
                }
            }
            assert!(!text.contains("conformsTo"));
        }
        assert!(render_book_xhtml(&book)
            .unwrap()
            .contains("role=\"doc-chapter\""));
    }
}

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
