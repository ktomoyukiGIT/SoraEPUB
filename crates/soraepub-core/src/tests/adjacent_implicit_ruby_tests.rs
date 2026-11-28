use super::*;

#[test]
fn adjacent_same_script_ruby_keeps_separate_bases() {
    for source in [
        "御めえ《﹅﹅﹅》のうち《﹅﹅》",
        "山《やま》川《かわ》",
        "one《ワン》two《ツー》",
    ] {
        let parsed = parse_aozora_line(source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let ruby: Vec<_> = parsed
            .block
            .ranges
            .iter()
            .filter(|r| r.kind == DecorationKind::Ruby)
            .collect();
        assert_eq!(ruby.len(), 2);
        assert_eq!(ruby[0].end, ruby[1].start);
        render_text_block(&parsed.block).unwrap();
    }
    let duplicate = parse_aozora_line("山《やま》《さん》");
    assert!(!duplicate.diagnostics.is_empty());
}
