use super::*;

#[test]
fn official_forms_match_target_ranges_and_keep_following_text() {
    for (start, end, target) in [
        (
            "左にルビ付き",
            "左に「そら」のルビ付き終わり",
            "の左に「そら」のルビ",
        ),
        (
            "左に注記付き",
            "左に「ママ」の注記付き終わり",
            "の左に「ママ」の注記",
        ),
        ("注記付き", "「ママ」の注記付き終わり", "に「ママ」の注記"),
    ] {
        let source = format!("前。［＃{start}］空［＃{end}］後。");
        let parsed = parse_aozora_line(&source);
        let reference = parse_aozora_line(&format!("前。空［＃「空」{target}］後。"));
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        assert_eq!(parsed.block.text, reference.block.text);
        assert_eq!(parsed.block.ranges, reference.block.ranges);
        assert!(render_text_block(&parsed.block).is_ok());
        assert!(source.contains(start));
    }
}

#[test]
fn gaiji_scalars_and_whole_base_opposite_ruby_share_existing_model() {
    let source = "前［＃太字］［＃左にルビ付き］｜※［＃か半濁点、1-4-87］𠀀《よみ》［＃左に「<&>」のルビ付き終わり］［＃太字終わり］後";
    let parsed = parse_aozora_line(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(parsed.block.text, "前か\u{309a}𠀀後");
    let rubies: Vec<_> = parsed
        .block
        .ranges
        .iter()
        .filter(|r| r.kind == DecorationKind::Ruby)
        .collect();
    assert_eq!(rubies.len(), 2);
    assert!(rubies.iter().all(|r| r.start == 1 && r.end == 4));
    let html = render_text_block(&parsed.block).unwrap();
    assert!(html.contains("&lt;&amp;&gt;"));
    assert_eq!(html.matches("𠀀").count(), 1);
    assert!(source.contains("※［＃"));
}

#[test]
fn literal_brackets_do_not_close_or_nest_pairs() {
    let source = "［＃左にルビ付き］《《［＃左にルビ付き］［＃左に「偽」のルビ付き終わり］》》空［＃左に「よみ」のルビ付き終わり］";
    let parsed = parse_aozora_line(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(
        parsed.block.text,
        "《［＃左にルビ付き］［＃左に「偽」のルビ付き終わり］》空"
    );
    assert_eq!(parsed.block.ranges.len(), 1);
    assert!(render_text_block(&parsed.block).is_ok());
}

#[test]
fn invalid_pairs_are_atomic_and_diagnose_original_start() {
    for body in [
        "［＃左にルビ付き］空［＃左に「」のルビ付き終わり］",
        "［＃左にルビ付き］［＃左に「そら」のルビ付き終わり］",
        "［＃左にルビ付き］空［＃「ママ」の注記付き終わり］",
        "［＃左にルビ付き］空［＃左に「※［＃文字、U+546D］」のルビ付き終わり］",
        "［＃左にルビ付き］空《そら》色［＃左に「sky」のルビ付き終わり］",
        "［＃注記付き］空《そら》［＃「ママ」の注記付き終わり］",
        "［＃左にルビ付き］［＃左に注記付き］空［＃左に「ママ」の注記付き終わり］［＃左に「sky」のルビ付き終わり］",
        "［＃左にルビ付き］［＃太字］空［＃左に「sky」のルビ付き終わり］",
    ] {
        let source = format!("𠀀。{body}後［＃未対応］");
        let parsed = parse_aozora_line(&source);
        assert_eq!(parsed.block.text, source);
        assert!(parsed.block.ranges.is_empty());
        assert_eq!(parsed.diagnostics.len(), 2, "{body}: {:?}", parsed.diagnostics);
        assert_eq!(parsed.diagnostics[0].byte_offset, "𠀀。".len());
        assert_eq!(parsed.diagnostics[1].byte_offset, source.find("［＃未対応］").unwrap());
        assert!(render_text_block(&parsed.block).is_ok());
    }
}

#[test]
fn later_target_and_implicit_duplicates_keep_diagnostics_and_renderability() {
    for suffix in ["［＃「空」の左に「ママ」の注記］", "《そら》《くう》"] {
        let source = format!("［＃左にルビ付き］空［＃左に「sky」のルビ付き終わり］{suffix}");
        let parsed = parse_aozora_line(&source);
        assert_eq!(parsed.diagnostics.len(), 1);
        assert!(parsed.block.text.contains(if suffix.starts_with('《') {
            "《くう》"
        } else {
            suffix
        }));
        assert!(render_text_block(&parsed.block).is_ok());
    }
}

#[test]
fn missing_ends_and_cross_line_pairs_remain_at_crlf_source_positions() {
    let source =
        "𠀀\r\n［＃左にルビ付き］空\r\n［＃左に「そら」のルビ付き終わり］\r\n後［＃未対応］";
    let (book, diags, lines) = import_aozora_with_lines("", source);
    assert_eq!(diags.len(), 3, "{diags:?}");
    for (diag, marker) in
        diags
            .iter()
            .zip(["［＃左にルビ付き］", "［＃左に「そら」", "［＃未対応］"])
    {
        assert_eq!(diag.byte_offset, source.find(marker).unwrap());
    }
    assert_eq!(lines.len(), 4);
    let html = render_book_xhtml(&book).unwrap();
    assert!(html.contains("［＃左にルビ付き］空"));
    assert!(html.contains("［＃左に「そら」のルビ付き終わり］"));
}

#[test]
fn fixture_preserves_lines_and_exports_vertical_and_horizontal() {
    let source = include_str!("../../../../tests/fixtures/paired_ruby.txt");
    let original = source.to_owned();
    let (mut book, diags, lines) = import_aozora_with_lines("左ルビ検証", source);
    assert!(diags.is_empty(), "{diags:?}");
    assert_eq!(lines.len(), source.lines().count());
    for mode in [WritingMode::VerticalRl, WritingMode::HorizontalTb] {
        book.writing_mode = mode;
        assert!(render_book_xhtml(&book).unwrap().contains("ruby"));
        assert!(!export_epub(&book).unwrap().is_empty());
    }
    assert_eq!(source, original);
}
