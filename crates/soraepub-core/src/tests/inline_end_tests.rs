use super::*;
#[test]
fn suffix_alignment_preserves_one_paragraph_and_scalar_ranges() {
    let p = parse_aozora_line("前の本文。［＃地付き］署名");
    assert!(p.diagnostics.is_empty());
    assert_eq!(p.block.text, "前の本文。署名");
    let r = &p.block.ranges[0];
    assert_eq!((r.start, r.end), (5, 7));
    assert_eq!(r.kind, DecorationKind::InlineEndAligned);
    assert_eq!(r.value.as_deref(), Some("0"));
    let html = render_block(&p.block.into()).unwrap();
    assert!(html.starts_with("<p class=\"has-inline-end\">前の本文。<span class=\"inline-end\""));
    assert_eq!(html.matches("<p").count(), 1);
    assert!(html.contains("margin-inline-end:0em\">署名</span>"));
}
#[test]
fn both_number_forms_and_original_offsets_survive_crlf_and_outer_indent() {
    for value in ["2", "２", "0", "０", "65535"] {
        let source =
            format!("［＃２字下げ］𠀀［＃地から{value}字上げ］名\r\n前［＃地付き］後［＃未知］");
        let (book, d, lines) = import_aozora_with_lines("", &source);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].byte_offset, source.find("［＃未知］").unwrap());
        assert_eq!(lines, vec![0, 1]);
        assert!(render_block(&book.chapters[0].blocks[0])
            .unwrap()
            .contains("inline-end"));
    }
}
#[test]
fn ruby_kunten_gaiji_and_crossing_bold_are_kept_on_both_sides() {
    let p = parse_aozora_line("前［＃地付き］署名《しょめい》");
    assert!(p.diagnostics.is_empty());
    let ruby = p
        .block
        .ranges
        .iter()
        .find(|r| r.kind == DecorationKind::Ruby)
        .unwrap();
    assert_eq!((ruby.start, ruby.end), (1, 3));
    let source="［＃太字］前《まえ》［＃地から２字上げ］※［＃説明、U+546D］《よみ》漢［＃レ］［＃太字終わり］";
    let p = parse_aozora_line(source);
    assert!(p.diagnostics.is_empty(), "{:?}", p.diagnostics);
    let html = render_text_block(&p.block).unwrap();
    assert_eq!(html.matches("class=\"bold\"").count(), 3);
    assert!(html.contains("<rt>まえ</rt>"));
    assert!(html.contains("<rt>よみ</rt>"));
    assert_eq!(html.matches("class=\"kaeriten\"").count(), 1);
    assert!(html.contains("呭"));
    let p = parse_aozora_line("漢［＃レ］［＃地付き］署名");
    let html = render_text_block(&p.block).unwrap();
    assert!(html.find("kaeriten").unwrap() < html.find("class=\"inline-end\"").unwrap());
}
#[test]
fn invalid_or_complex_markers_remain_literal_with_diagnostics() {
    for source in [
        "前［＃地付き］",
        "前［＃地から65536字上げ］後",
        "前［＃地から-1字上げ］後",
        "前［＃地付き",
        "［＃割り注］前［＃地付き］後［＃割り注終わり］",
        "［＃同行小見出し］前［＃地付き］後［＃同行小見出し終わり］",
        "前［＃地付き］後［＃地付き］名",
        "｜前［＃地付き］後《よみ》",
    ] {
        let p = parse_aozora_line(source);
        assert!(!p.diagnostics.is_empty(), "{source}");
        assert!(p.block.text.contains("［＃") || p.block.text.contains("《よみ》"));
        assert!(
            render_text_block(&p.block).is_ok(),
            "{source}: {:?}",
            p.block
        );
    }
}
#[test]
fn suffix_heading_warichu_and_literal_scopes_are_not_lost() {
    for source in [
        "前［＃地付き］［＃割り注］二行の注［＃割り注終わり］",
        "前［＃地付き］［＃同行小見出し］署名［＃同行小見出し終わり］",
    ] {
        let p = parse_aozora_line(source);
        assert!(p.diagnostics.is_empty());
        assert!(render_text_block(&p.block).is_ok());
    }
    let p = parse_aozora_line("《《前［＃地付き］後》》 漢《［＃地付き］》");
    assert!(p.diagnostics.is_empty());
    assert!(!p
        .block
        .ranges
        .iter()
        .any(|r| r.kind == DecorationKind::InlineEndAligned));
}
#[test]
fn standalone_end_alignment_stays_a_block_and_column_break_stays_diagnosed() {
    let (book, d, lines) = import_aozora_with_lines("", "［＃地付き］署名\n［＃改段］\n次の本文。");
    assert!(matches!(
        book.chapters[0].blocks[0],
        Block::Structured(StructuredBlock::EndAligned { .. })
    ));
    assert_eq!(d.len(), 1);
    assert!(d[0].message.contains("改段"));
    assert_eq!(lines, vec![0, 1, 2]);
    assert!(render_block(&book.chapters[0].blocks[1])
        .unwrap()
        .contains("［＃改段］"));
    assert!(!book.chapters[0]
        .blocks
        .iter()
        .any(|b| matches!(b, Block::Structured(StructuredBlock::PageBreak))));
}
#[test]
fn json_roundtrip_and_invalid_direct_ranges() {
    let p = parse_aozora_line("前［＃地付き］名");
    let json = serde_json::to_string(&p.block).unwrap();
    assert_eq!(serde_json::from_str::<TextBlock>(&json).unwrap(), p.block);
    for (start, end, value) in [
        (0, 0, "0"),
        (1, 1, "0"),
        (1, 2, "-1"),
        (1, 2, "x"),
        (1, 2, "65536"),
    ] {
        let mut b = p.block.clone();
        b.ranges[0].start = start;
        b.ranges[0].end = end;
        b.ranges[0].value = Some(value.into());
        assert_eq!(
            render_text_block(&b),
            Err(RenderError::InvalidInlineEndAligned)
        );
    }
    let mut b = p.block;
    b.ranges.push(b.ranges[0].clone());
    assert_eq!(
        render_text_block(&b),
        Err(RenderError::InvalidInlineEndAligned)
    );
}
