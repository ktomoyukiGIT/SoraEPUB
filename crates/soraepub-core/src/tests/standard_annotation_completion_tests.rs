use super::*;

#[test]
fn short_decoration_starts_work_with_ruby_and_across_lines() {
    for (name, kind) in [
        ("太字", DecorationKind::Bold),
        ("斜体", DecorationKind::Italic),
        ("ゴシック", DecorationKind::Gothic),
        ("大きな文字", DecorationKind::Large),
        ("小さな文字", DecorationKind::Small),
    ] {
        let parsed = parse_aozora_line(&format!("前［＃{name}］猫《ねこ》［＃{name}終わり］後"));
        assert!(
            parsed.diagnostics.is_empty(),
            "{name}: {:?}",
            parsed.diagnostics
        );
        assert_eq!(parsed.block.text, "前猫後");
        assert!(parsed
            .block
            .ranges
            .iter()
            .any(|r| r.kind == kind && r.start == 1 && r.end == 2));
        let (_, diagnostics) =
            import_aozora_text("", &format!("［＃{name}］一行\n次の行［＃{name}終わり］"));
        assert!(diagnostics.is_empty());
    }
    let (_, diagnostics) = import_aozora_text("", "［＃太字］未終了");
    assert_eq!(diagnostics.len(), 1);
    let unknown = parse_aozora_line("［＃未知太字］本文");
    assert!(!unknown.diagnostics.is_empty());
    assert!(unknown.block.text.contains("［＃未知太字］"));
}

#[test]
fn target_heading_compares_displayed_text_without_ruby_markup() {
    let source = "［＃２字下げ］独《ひと》り寝《ね》の別《わか》れ［＃「独り寝の別れ」は大見出し］";
    let (book, diagnostics, lines) = import_aozora_with_lines("", source);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(lines, vec![0]);
    let html = render_book_xhtml(&book).unwrap();
    assert!(html.contains("<h2>"));
    assert_eq!(html.matches("<ruby").count(), 3);
    assert!(html.contains("margin-inline-start:2em"));
    let (_, diagnostics) = import_aozora_text("", "猫《ねこ》［＃「犬」は大見出し］");
    assert!(!diagnostics.is_empty());
}
