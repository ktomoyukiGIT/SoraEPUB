use super::*;

#[test]
fn implicit_ruby_preserves_kanji_variation_sequences_and_adjacent_bases() {
    for base in [
        "葛\u{e0100}",
        "葛\u{e0100}城",
        "葛城\u{e01ef}",
        "漢\u{fe00}",
    ] {
        let source = format!("かな{base}《よみ》川\u{e0101}《かわ》");
        let parsed = parse_aozora_line(&source);
        assert!(
            parsed.diagnostics.is_empty(),
            "{source}: {:?}",
            parsed.diagnostics
        );
        assert_eq!(parsed.block.text, format!("かな{base}川\u{e0101}"));
        let ruby: Vec<_> = parsed
            .block
            .ranges
            .iter()
            .filter(|r| r.kind == DecorationKind::Ruby)
            .collect();
        assert_eq!((ruby[0].start, ruby[0].end), (2, 2 + base.chars().count()));
        assert_eq!((ruby[1].start, ruby[1].end), (ruby[0].end, ruby[0].end + 2));
        assert_eq!(
            render_text_block(&parsed.block).unwrap(),
            format!("かな<ruby>{base}<rt>よみ</rt></ruby><ruby>川\u{e0101}<rt>かわ</rt></ruby>")
        );
    }
}

#[test]
fn implicit_ruby_does_not_attach_isolated_or_non_kanji_variation_selectors() {
    for base in [
        "\u{e0100}",
        "a\u{e0100}",
        "あ\u{e0100}",
        "漢\u{e0100}\u{e0101}",
        "漢\u{e01f0}",
    ] {
        let source = format!("{base}《よみ》");
        let parsed = parse_aozora_line(&source);
        assert_eq!(parsed.diagnostics.len(), 1, "{source}");
        assert_eq!(parsed.block.text, source);
        assert!(!parsed
            .block
            .ranges
            .iter()
            .any(|r| r.kind == DecorationKind::Ruby));
    }
}

#[test]
fn implicit_variation_ruby_keeps_decoration_and_original_diagnostic_offsets() {
    let prefix = "前\r\n［＃太字］葛\u{e0100}《くず》［＃太字終わり］";
    let (book, diagnostics) = import_aozora_text("", &format!("{prefix}［＃未知］"));
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].byte_offset, prefix.len());
    let html = render_book_xhtml(&book).unwrap();
    assert!(html.contains("葛\u{e0100}"));
    assert!(html.contains("<rt>くず</rt>"));
    assert!(html.contains("class=\"bold\""));
}

#[test]
fn implicit_ruby_covers_single_script_runs_without_crossing_boundaries() {
    for (source, base) in [
        ("かな《カナ》", "かな"),
        ("カナ《かな》", "カナ"),
        ("letter《レター》", "letter"),
        ("𠮷野《よしの》", "𠮷野"),
        ("〇〇《まるまる》", "〇〇"),
        ("コーヒー《coffee》", "コーヒー"),
    ] {
        let parsed = parse_aozora_line(source);
        assert!(
            parsed.diagnostics.is_empty(),
            "{source}: {:?}",
            parsed.diagnostics
        );
        assert_eq!(parsed.block.text, base);
        assert_eq!(parsed.block.ranges[0].start, 0);
        assert_eq!(parsed.block.ranges[0].end, base.chars().count());
        assert!(render_text_block(&parsed.block)
            .unwrap()
            .starts_with("<ruby>"));
    }
    let parsed = parse_aozora_line("前かな《カナ》と猫《ねこ》");
    assert_eq!(parsed.block.ranges[0].start, 1);
    assert_eq!(parsed.block.ranges[0].end, 3);
}
#[test]
fn target_notes_use_latest_occurrence_and_support_mama_and_left_side() {
    let parsed =
        parse_aozora_line("猫と猫［＃「猫」に「ママ」の注記］、空［＃「空」の左に「そら」のルビ］");
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(parsed.block.text, "猫と猫、空");
    assert_eq!(parsed.block.ranges[0].start, 2);
    assert_eq!(parsed.block.ranges[1].side.as_deref(), Some("left"));
    let html = render_text_block(&parsed.block).unwrap();
    assert!(html.starts_with("猫と<ruby>猫<rt>ママ</rt></ruby>"));
    assert!(html.contains("<ruby class=\"ruby-under\">空<rt>そら</rt></ruby>"));
}
#[test]
fn opposite_readings_and_crossing_emphasis_render_each_base_once() {
    let parsed =
        parse_aozora_line("青空《あおぞら》［＃「青空」の左に「sky」のルビ］［＃「空」に傍点］");
    assert!(parsed.diagnostics.is_empty());
    let html = render_text_block(&parsed.block).unwrap();
    assert_eq!(html.matches("<rt>").count(), 2);
    assert_eq!(html.matches('青').count(), 1);
    assert_eq!(html.matches('空').count(), 1);
    assert!(html.contains("class=\"emphasis\""));
    assert!(html.contains("<rt>sky</rt>"));
}
#[test]
fn overlapping_or_missing_target_is_diagnosed_with_original_byte_position() {
    let first = "前\n青空文庫《あおぞらぶんこ》";
    let source = format!("{first}［＃「空文庫」の左に「部分」のルビ］");
    let (book, diagnostics) = import_aozora_text("", &source);
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].byte_offset, first.len());
    let html = render_book_xhtml(&book).unwrap();
    assert!(html.contains("［＃「空文庫」の左に「部分」のルビ］"));
    let parsed =
        parse_aozora_line("猫《ねこ》［＃「猫」に「別」のルビ］［＃「不在」に「ママ」の注記］");
    assert_eq!(parsed.diagnostics.len(), 2);
    assert!(render_text_block(&parsed.block).is_ok());
}
#[test]
fn annotation_readings_escape_xml_and_do_not_parse_html() {
    let parsed = parse_aozora_line("猫［＃「猫」の左に「<&>」の注記］");
    assert!(parsed.diagnostics.is_empty());
    assert!(render_text_block(&parsed.block)
        .unwrap()
        .contains("<rt>&lt;&amp;&gt;</rt>"));
}
