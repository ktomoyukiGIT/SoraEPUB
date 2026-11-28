use super::*;
#[test]
fn unicode_gaiji_with_ruby_and_decoration() {
    let p = parse_aozora_line("［＃太字］｜※［＃「口＋世」、U+546D、135-7］《よみ》※［＃補助漢字、U+20000］［＃太字終わり］");
    assert!(p.diagnostics.is_empty(), "{:?}", p.diagnostics);
    assert_eq!(p.block.text, "呭𠀀");
    let html = render_text_block(&p.block).unwrap();
    assert!(html.contains("<rt>よみ</rt>"));
    assert!(p
        .block
        .ranges
        .iter()
        .any(|r| r.kind == DecorationKind::Ruby && r.start == 0 && r.end == 1));
    assert!(html.contains("𠀀"));
}
#[test]
fn invalid_and_unresolved_gaiji_are_atomic_and_keep_offsets() {
    for note in [
        "説明、U+D800",
        "説明、U+110000",
        "説明、U+0000",
        "説明、U+E000",
        "説明、U+FFFF",
        "説明、U+FE0F",
        "説明、U+202E",
        "説明、U+546D、余分",
        "説明、U+546D、1-2、U+0041",
        "説明、U+12",
        "説明、u+546D",
        "二の字点、1-0-22",
        "「口＋世」、135-7",
    ] {
        let source = format!("前※［＃{note}］後［＃未知］");
        let p = parse_aozora_line(&source);
        assert_eq!(p.block.text, source);
        assert_eq!(p.diagnostics.len(), 2);
        assert_eq!(p.diagnostics[0].byte_offset, "前".len());
        assert_eq!(
            p.diagnostics[1].byte_offset,
            source.find("［＃未知").unwrap()
        );
    }
}
#[test]
fn gaiji_literal_and_xml_metacharacters() {
    let p = parse_aozora_line(
        "《《※［＃説明、U+546D］》》※［＃小なり、U+003C］※［＃アンパサンド、U+0026］",
    );
    assert!(p.diagnostics.is_empty());
    assert_eq!(p.block.text, "《※［＃説明、U+546D］》<&");
    assert!(render_text_block(&p.block).unwrap().contains("&lt;&amp;"));
}
#[test]
fn document_offsets_use_original_crlf_source() {
    let source = "※［＃説明、U+546D］\r\n前※［＃説明、U+D800］";
    let (_, d) = import_aozora_text("", source);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].byte_offset, source.rfind('※').unwrap());
}
