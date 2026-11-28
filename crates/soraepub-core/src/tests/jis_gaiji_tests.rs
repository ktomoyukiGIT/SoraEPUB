use super::*;

#[test]
fn official_forms_supplementary_and_compatibility_are_not_normalized() {
    let parsed = parse_aozora_line("※［＃説明、第3水準1-84-77］※［＃二の字点、1-02-22］※［＃説明、第4水準2-1-1、135-上-7］※［＃説明、1-14-2］※［＃説明、1-14-24］");
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(parsed.block.text, "挘〻𠂉𠀋\u{fa30}");
}

#[test]
fn multiple_scalars_are_preserved_in_ruby_decoration_and_heading() {
    let p = parse_aozora_line("前［＃太字］｜※［＃説明、1-4-87］《よみ》［＃太字終わり］後");
    assert!(p.diagnostics.is_empty(), "{:?}", p.diagnostics);
    assert_eq!(p.block.text, "前か\u{309a}後");
    for kind in [DecorationKind::Bold, DecorationKind::Ruby] {
        assert!(p
            .block
            .ranges
            .iter()
            .any(|r| r.kind == kind && r.start == 1 && r.end == 3));
    }
    let html = render_text_block(&p.block).unwrap();
    assert!(html.contains("<rt>よみ</rt>"));
    let (book, diagnostics) = import_aozora_text(
        "",
        "｜※［＃説明、1-4-87］《よみ》［＃「か\u{309a}」は中見出し］",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert!(render_book_xhtml(&book).unwrap().contains("<rt>よみ</rt>"));
    assert_eq!(
        parse_aozora_line("※［＃説明、1-11-69］").block.text,
        "\u{2e9}\u{2e5}"
    );
}

#[test]
fn malformed_and_unassigned_remain_atomic_at_original_offsets() {
    for code in [
        "0-1-1",
        "3-1-1",
        "1-00-1",
        "1-1-95",
        "1-4-92",
        "2-2-1",
        "2-94-94",
        "1-13-80",
        "１-２-22",
        "1-002-22",
        "1-2-22余分",
        " 1-2-22",
        "1-2",
        "1-2-22-3",
        "第3水準2-1-1",
        "第4水準1-84-77",
        "第5水準1-84-77",
        "1-2-22、U+303B",
    ] {
        let raw = format!("※［＃説明、{code}］");
        let source = format!("※［＃説明、1-14-2］\r\n前{raw}後［＃未知］");
        let (book, d) = import_aozora_text("", &source);
        assert_eq!(d.len(), 2, "{code}: {d:?}");
        assert_eq!(d[0].byte_offset, source.rfind('※').unwrap());
        assert_eq!(d[1].byte_offset, source.find("［＃未知］").unwrap());
        assert!(render_book_xhtml(&book).unwrap().contains(&raw));
    }
}

#[test]
fn mapped_syntax_and_xml_are_literal_and_reading_is_not_recursive() {
    let p = parse_aozora_line(
        "※［＃説明、1-1-67］※［＃説明、1-1-42］※［＃説明、1-1-85］※［＃説明、1-1-35］",
    );
    assert!(p.diagnostics.is_empty());
    assert_eq!(p.block.text, "<(&|");
    assert!(render_text_block(&p.block).unwrap().contains("&lt;(&amp;|"));
    let p = parse_aozora_line("《《※［＃説明、1-2-22］》》｜字《※［＃説明、1-2-22］》");
    assert!(p.diagnostics.is_empty());
    assert!(p.block.text.starts_with("《※［＃説明、1-2-22］》"));
    assert!(render_text_block(&p.block)
        .unwrap()
        .contains("<rt>※［＃説明、1-2-22］</rt>"));
}

#[test]
fn fixture_keeps_source_lines_and_exports() {
    let source = include_str!("../../../../tests/fixtures/jis_gaiji.txt");
    let (book, diagnostics, lines) = import_aozora_with_lines("", source);
    assert!(diagnostics.is_empty());
    assert_eq!(lines, vec![0, 1, 2, 3, 4]);
    assert!(!export_epub(&book).unwrap().is_empty());
}
