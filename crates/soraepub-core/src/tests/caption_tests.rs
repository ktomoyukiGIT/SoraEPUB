use super::*;
#[test]
fn fullwidth_colon_caption_and_slash_breaks_are_shared_with_epub() {
    let source = "［＃図（fig_01.jpg）入る：リチャード・ミドルトン／Ｅ・Ｏ・ホッペ撮影］";
    let (book, diagnostics, lines) = import_aozora_with_lines("", source);
    assert!(diagnostics.is_empty());
    assert_eq!(lines, vec![0]);
    let preview = render_chapter_xhtml(&book.chapters[0], WritingMode::VerticalRl).unwrap();
    assert!(
        preview.contains("<figcaption>リチャード・ミドルトン<br />Ｅ・Ｏ・ホッペ撮影</figcaption>")
    );
    let bytes = export_epub_with_assets(
        &book,
        &[EpubAsset {
            path: "fig_01.jpg".into(),
            media_type: "image/jpeg".into(),
            data: vec![1, 2],
            cover: false,
        }],
    )
    .unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xhtml = String::new();
    std::io::Read::read_to_string(
        &mut zip.by_name("OEBPS/text/chapter1.xhtml").unwrap(),
        &mut xhtml,
    )
    .unwrap();
    assert_eq!(xhtml, preview);
}
#[test]
fn caption_is_escaped_and_first_colon_only_is_separator() {
    let (book, diagnostics) =
        import_aozora_text("", "［＃挿絵（a.png）入る：<説明>&／撮影：氏名/A］");
    assert!(diagnostics.is_empty());
    let xhtml = render_chapter_xhtml(&book.chapters[0], WritingMode::HorizontalTb).unwrap();
    assert!(xhtml.contains("<figcaption>&lt;説明&gt;&amp;<br />撮影：氏名/A</figcaption>"));
}
