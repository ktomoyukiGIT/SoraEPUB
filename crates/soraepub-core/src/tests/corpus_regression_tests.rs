use super::*;
#[test]
fn top_relative_indent_alias_matches_existing_indent_without_losing_source() {
    for source in [
        "［＃天から３字下げ］本文",
        "［＃ここから天から２字下げ］\n本文\n［＃ここで字下げ終わり］",
    ] {
        let (book, d) = import_aozora_text("", source);
        assert!(d.is_empty(), "{d:?}");
        let (plain, plain_d) = import_aozora_text("", &source.replace("天から", ""));
        assert!(plain_d.is_empty());
        assert_eq!(book, plain);
        assert_eq!(
            render_book_xhtml(&book).unwrap(),
            render_book_xhtml(&plain).unwrap()
        );
    }
    for source in [
        "［＃天から三字下げ］本文",
        "［＃天から-1字下げ］本文",
        "［＃天から２字下げ、未知］本文",
    ] {
        let (b, d) = import_aozora_text("", source);
        assert!(!d.is_empty());
        assert!(render_book_xhtml(&b).unwrap().contains(source));
    }
}
#[test]
fn non_kanji_ruby_has_script_and_symbol_boundaries() {
    for (source, base) in [
        ("前８《エイト》", "８"),
        ("前γ《ガムマア》", "γ"),
        ("前λθ《ラムダシータ》", "λθ"),
        ("前א《アレフ》", "א"),
        ("前？《疑問符》", "？"),
        ("前＋《十字》", "＋"),
        ("前１２3《数字》", "１２3"),
        ("前？！《感嘆符》", "！"),
    ] {
        let parsed = parse_aozora_line(source);
        assert!(
            parsed.diagnostics.is_empty(),
            "{source}: {:?}",
            parsed.diagnostics
        );
        let ruby = parsed
            .block
            .ranges
            .iter()
            .find(|r| r.kind == DecorationKind::Ruby)
            .unwrap();
        assert_eq!(
            parsed
                .block
                .text
                .chars()
                .skip(ruby.start)
                .take(ruby.end - ruby.start)
                .collect::<String>(),
            base
        );
    }
    let p = parse_aozora_line("α《アルファ》β《ベータ》");
    assert_eq!(p.block.ranges[1].start, 1);
    assert_eq!(p.block.ranges[1].end, 2);
    for source in [
        "《》",
        "前［＃未知］《よみ》",
        "前。例《れい》［＃未知］《よみ》",
        "《《γ《ガムマア》》》",
    ] {
        let parsed = parse_aozora_line(source);
        if source.contains("未知") {
            assert!(parsed.block.text.contains("［＃未知］《よみ》"));
            assert!(!parsed.diagnostics.is_empty());
        } else {
            assert!(parsed
                .block
                .text
                .contains(source.trim_start_matches("《《").trim_end_matches("》》")));
        }
    }
}
#[test]
fn coded_non_kanji_ruby_and_kanji_font_sizes_keep_readings_and_text() {
    let source = include_str!("../../../../tests/fixtures/corpus_regressions.txt");
    let (book, d, lines) = import_aozora_with_lines("", source);
    assert!(d.is_empty(), "{d:?}");
    assert_eq!(lines, [0, 1, 2, 3, 4]);
    let x = render_book_xhtml(&book).unwrap();
    assert!(x.contains("<ruby>ℵ<rt>アレフ</rt></ruby>"));
    assert!(x.contains("class=\"size-small-1 small\">阿"));
    assert!(x.contains("ぎゃあぎあ"));
    assert!(export_epub(&book).is_ok());
    for (n, value) in [
        ("一", 1),
        ("二", 2),
        ("三", 3),
        ("四", 4),
        ("五", 5),
        ("六", 6),
    ] {
        let p = parse_aozora_line(&format!("字［＃「字」は{n}段階小さな文字］"));
        assert!(p.diagnostics.is_empty());
        assert_eq!(p.block.ranges[0].value, Some(value.to_string()));
    }
    for source in [
        "字［＃「字」は七段階小さな文字］",
        "字［＃「字」は一〇段階小さな文字］",
        "字［＃「別」は一段階小さな文字］",
    ] {
        let p = parse_aozora_line(source);
        assert!(!p.diagnostics.is_empty());
        assert!(p.block.text.contains("［＃"));
    }
}
