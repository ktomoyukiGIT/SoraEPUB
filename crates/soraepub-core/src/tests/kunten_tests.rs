use super::*;

#[test]
fn official_forms_keep_body_text_and_anchor_scalar_offsets() {
    let parsed = parse_aozora_line("自［＃二］女王國［＃一］東度［＃レ］海千餘里。");
    assert!(parsed.diagnostics.is_empty());
    assert_eq!(parsed.block.text, "自女王國東度海千餘里。");
    let marks: Vec<_> = parsed
        .block
        .ranges
        .iter()
        .map(|r| (r.start, r.end, r.value.as_deref().unwrap()))
        .collect();
    assert_eq!(marks, vec![(1, 1, "二"), (4, 4, "一"), (6, 6, "レ")]);
    let html = render_text_block(&parsed.block).unwrap();
    assert_eq!(html.matches("class=\"kaeriten\"").count(), 3);
    assert!(html.contains("<sub class=\"kaeriten\">二</sub>"));
}

#[test]
fn mixed_marks_share_anchor_and_render_once_outside_opposed_ruby() {
    let parsed = parse_aozora_line(
        "未《いま》［＃「未」の左に「ザル」のルビ］［＃（ダ）］［＃レ］若［＃（カ）］［＃二］",
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(parsed.block.text, "未若");
    let html = render_text_block(&parsed.block).unwrap();
    assert_eq!(html.matches("class=\"kunten\"").count(), 2);
    assert!(html.contains("</ruby><span class=\"kunten\"><sup class=\"okurigana\">ダ</sup><sub class=\"kaeriten\">レ</sub>"));
    assert_eq!(html.matches("class=\"okurigana\"").count(), 2);
    assert!(html.contains("<rt>ザル</rt>"));
}

#[test]
fn tateten_coded_and_image_gaiji_support_parents_without_guessing() {
    for source in [
        "而敬‐［＃二］祭天神地祇［＃一］。",
        "※［＃説明、U+20000］［＃（弖）］",
        "※［＃説明、第3水準1-84-77］［＃上レ］",
        "※［＃画像外字（glyph.png）：漢字］［＃レ］",
    ] {
        let p = parse_aozora_line(source);
        assert!(p.diagnostics.is_empty(), "{source}: {:?}", p.diagnostics);
        assert!(render_text_block(&p.block)
            .unwrap()
            .contains("class=\"kunten\""));
    }
}

#[test]
fn accepted_values_and_unhandled_values_are_explicit() {
    for value in [
        "レ", "一", "二", "三", "四", "上", "中", "下", "甲", "乙", "丙", "丁", "天", "地", "人",
        "一レ", "上レ",
    ] {
        assert!(parse_aozora_line(&format!("漢［＃{value}］"))
            .diagnostics
            .is_empty());
    }
    for value in ["ノ", "シクシテ", "弖", "爾", "支", "かな"] {
        let p = parse_aozora_line(&format!("漢［＃（{value}）］"));
        assert!(p.diagnostics.is_empty());
        assert_eq!(p.block.text, "漢");
    }
    for note in [
        "五",
        "甲レ",
        "レ一",
        "（）",
        "（ABC）",
        "（<img src=\"x.png\">）",
        "（ノ［＃図（x.png）入る］）",
    ] {
        let source = format!("漢［＃{note}］");
        let (book, diagnostics) = import_aozora_text("", &source);
        assert_eq!(diagnostics.len(), 1, "{source}");
        let Block::Paragraph(p) = &book.chapters[0].blocks[0] else {
            panic!()
        };
        assert_eq!(p.text, source);
        assert!(export_epub(&book).is_ok());
    }
}

#[test]
fn invalid_parents_duplicates_order_and_unclosed_notes_preserve_source_offsets() {
    for source in [
        "［＃レ］",
        "a［＃レ］",
        "漢 ［＃（ノ）］",
        "漢［＃レ］［＃一］",
        "漢［＃レ］［＃（ノ）］",
        "漢［＃（ノ）］［＃（ニ）］",
    ] {
        let p = parse_aozora_line(source);
        assert_eq!(p.diagnostics.len(), 1, "{source}");
        assert!(p.block.text.contains("［＃"));
        assert_eq!(p.diagnostics[0].byte_offset, source.rfind("［＃").unwrap());
    }
    for raw in ["［＃（ノ）", "［＃レ"] {
        let source = format!("𠀀{raw}");
        let p = parse_aozora_line(&source);
        assert_eq!(p.block.text, source);
        assert_eq!(p.diagnostics[0].byte_offset, 4);
    }
    let (_, diagnostics, lines) =
        import_aozora_with_lines("", "𠀀［＃二］\r\n漢［＃（ノ）］［＃未知］");
    assert_eq!(lines, vec![0, 1]);
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(
        diagnostics[0].byte_offset,
        "𠀀［＃二］\r\n漢［＃（ノ）］".len()
    );
}

#[test]
fn warichu_heading_boundaries_and_bold_keep_each_anchor_once() {
    for source in [
        "［＃割り注］漢［＃レ］字［＃（ノ）］［＃割り注終わり］",
        "［＃同行小見出し］漢［＃レ］［＃同行小見出し終わり］後",
        "［＃太字］漢［＃（ノ）］［＃太字終わり］",
        "漢［＃レ］［＃「漢」は窓小見出し］後",
    ] {
        let p = parse_aozora_line(source);
        assert!(p.diagnostics.is_empty(), "{source}: {:?}", p.diagnostics);
        let expected = p.block.ranges.iter().filter(|r| is_kunten(&r.kind)).count();
        let html = render_text_block(&p.block).unwrap();
        assert_eq!(
            html.matches("class=\"kaeriten\"").count()
                + html.matches("class=\"okurigana\"").count(),
            expected,
            "{html}"
        );
    }
}

#[test]
fn interior_ruby_is_rejected_and_literal_reading_scopes_remain_literal() {
    let p = parse_aozora_line("｜漢［＃レ］字《よみ》");
    assert_eq!(p.diagnostics.len(), 1);
    assert!(p.block.text.contains("《よみ》"));
    let p = parse_aozora_line("漢［＃レ］字《じ》");
    assert!(p.diagnostics.is_empty());
    let ruby = p
        .block
        .ranges
        .iter()
        .find(|r| r.kind == DecorationKind::Ruby)
        .unwrap();
    assert_eq!((ruby.start, ruby.end), (1, 2));
    assert_eq!(
        render_text_block(&p.block)
            .unwrap()
            .matches("class=\"kaeriten\"")
            .count(),
        1
    );
    let p = parse_aozora_line("《《漢［＃レ］》》");
    assert!(p.diagnostics.is_empty());
    assert!(p.block.ranges.is_empty());
    let p = parse_aozora_line("漢《［＃（ノ）］》");
    assert_eq!(p.block.ranges.len(), 1);
    assert_eq!(p.block.ranges[0].value.as_deref(), Some("［＃（ノ）］"));
}

#[test]
fn json_roundtrip_and_invalid_direct_models() {
    let p = parse_aozora_line("漢［＃（ノ）］［＃二］");
    let json = serde_json::to_string(&p.block).unwrap();
    assert!(json.contains("okurigana") && json.contains("kaeriten"));
    assert_eq!(serde_json::from_str::<TextBlock>(&json).unwrap(), p.block);
    for (start, end, value) in [(0, 0, "ノ"), (0, 1, "ノ"), (1, 1, "<script>"), (1, 1, "")] {
        let mut block = p.block.clone();
        block.ranges.truncate(1);
        block.ranges[0].start = start;
        block.ranges[0].end = end;
        block.ranges[0].value = Some(value.into());
        assert_eq!(render_text_block(&block), Err(RenderError::InvalidKunten));
    }
    let mut block = p.block;
    block.ranges.push(block.ranges[0].clone());
    assert_eq!(render_text_block(&block), Err(RenderError::InvalidKunten));
}
