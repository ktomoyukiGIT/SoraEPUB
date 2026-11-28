use super::*;
#[test]
fn boundary_groups_footer_without_dropping_lines_or_creating_pages() {
    let source = "本文《ほんぶん》。\r\n［＃本文終わり］\r\n入力：人\r\n校正：別の人";
    let (book, d, lines) = import_aozora_with_lines("", source);
    assert!(d.is_empty());
    assert_eq!(lines, vec![0, 1, 2, 3]);
    let blocks = &book.chapters[0].blocks;
    assert_eq!(blocks.len(), 2);
    let Block::Structured(StructuredBlock::AfterText { blocks: tail }) = &blocks[1] else {
        panic!()
    };
    assert_eq!(tail.len(), 3);
    assert!(matches!(
        tail[0],
        Block::Structured(StructuredBlock::BodyEnd)
    ));
    let html = render_book_xhtml(&book).unwrap();
    assert!(html.contains("<div class=\"after-text\"><p class=\"body-end\"></p>"));
    assert!(html.contains("入力：人") && html.contains("校正：別の人"));
    assert!(!html.contains("［＃本文終わり］"));
    assert!(!html.contains("class=\"page-break\""));
    let json = serde_json::to_string(&book).unwrap();
    assert_eq!(serde_json::from_str::<Book>(&json).unwrap(), book);
}
#[test]
fn later_chapters_layouts_images_and_toc_stay_in_footer() {
    let source="本文\n［＃本文終わり］\n［＃章：記録］\n［＃ここから2字下げ］\n［＃図（a.png）入る］\n※［＃画像外字（g.png）：字］\n［＃改ページ］\n後半\n［＃ここで字下げ終わり］";
    let (book, d, lines) = import_aozora_with_lines("", source);
    assert!(d.is_empty(), "{d:?}");
    assert_eq!(lines, vec![0, 1, 2, 4, 5, 6, 7]);
    assert!(matches!(
        book.chapters[1].blocks[0],
        Block::Structured(StructuredBlock::AfterText { .. })
    ));
    assert_eq!(
        export_epub(&book),
        Err(RenderError::MissingAsset("a.png".into()))
    );
    let assets = ["a.png", "g.png"].map(|p| EpubAsset {
        path: p.into(),
        media_type: "image/png".into(),
        data: vec![1],
        cover: false,
    });
    let zip = export_epub_with_assets(&book, &assets).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
    let mut nav = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("OEBPS/nav.xhtml").unwrap(), &mut nav).unwrap();
    assert!(nav.contains("記録"));
    assert!(
        render_chapter_xhtml(&book.chapters[1], WritingMode::VerticalRl)
            .unwrap()
            .contains("after-text")
    );
}
#[test]
fn duplicate_inline_nested_or_literal_markers_do_not_start_a_footer() {
    for source in [
        "前［＃本文終わり］後",
        "［＃ここから2字下げ］\n［＃本文終わり］\n［＃ここで字下げ終わり］",
        "［＃太字］\n［＃本文終わり］\n［＃太字終わり］",
        "［＃ここから小見出し］\n［＃本文終わり］\n［＃ここで小見出し終わり］",
        "《《［＃本文終わり］》》",
        "［＃本文終わり］［＃図（a.png）入る］",
    ] {
        let (book, _, _) = import_aozora_with_lines("", source);
        let html = render_book_xhtml(&book).unwrap();
        assert!(!html.contains("class=\"after-text\""), "{source}");
        assert!(html.contains("［＃本文終わり］"), "{source}");
    }
    let source = "本文\n［＃本文終わり］\n記録\n［＃本文終わり］\n末尾";
    let (book, d, _) = import_aozora_with_lines("", source);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].byte_offset, source.rfind("［＃本文終わり］").unwrap());
    let html = render_book_xhtml(&book).unwrap();
    assert_eq!(html.matches("class=\"after-text\"").count(), 1);
    assert!(html.contains("［＃本文終わり］"));
}
#[test]
fn empty_footer_is_retained_and_bibliography_is_not_inferred() {
    let (book, d, lines) = import_aozora_with_lines("", "［＃本文終わり］");
    assert!(d.is_empty());
    assert_eq!(lines, vec![0]);
    assert!(render_book_xhtml(&book).unwrap().contains("body-end"));
    let (book, d, _) = import_aozora_with_lines("", "本文\n底本：本\n入力：人");
    assert!(d.is_empty());
    assert!(!render_book_xhtml(&book)
        .unwrap()
        .contains("class=\"after-text\""));
}
