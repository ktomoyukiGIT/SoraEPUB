use super::*;

#[test]
fn editorial_forms_preserve_corrected_body_readings_and_raw_notes() {
    for source in [
        "紋附だとか［＃「紋附だとか」は底本では「絞附だとか」］",
        "広場へに［＃「広場へに」はママ］",
        "籠《ざる》［＃ルビの「ざる」は底本では「さる」］",
        "お湯《ゆう》［＃ルビの「ゆう」はママ］",
    ] {
        let p = parse_aozora_line(source);
        assert!(p.diagnostics.is_empty(), "{:?}", p.diagnostics);
        let notes: Vec<_> = p
            .block
            .ranges
            .iter()
            .filter(|r| r.kind == DecorationKind::EditorialNote)
            .collect();
        assert_eq!(notes.len(), 1);
        let html = render_text_block(&p.block).unwrap();
        assert!(html.contains("class=\"notes\""));
        assert!(html.contains(&escape_html(&source[source.find("［＃").unwrap()..])));
    }
    let p = parse_aozora_line("吹喋［＃「喋」に「ママ」の注記］");
    assert!(p.diagnostics.is_empty());
    assert_eq!(p.block.text, "吹喋");
    assert_eq!(p.block.ranges[0].kind, DecorationKind::Ruby);
}

#[test]
fn editorial_words_do_not_activate_decorations_or_become_later_reference_targets() {
    let p=parse_aozora_line("本文［＃「本文」は底本では「太字と幻語」］［＃「幻語」はママ］［＃「幻語」に「よみ」のルビ］");
    assert_eq!(p.diagnostics.len(), 2);
    assert_eq!(p.block.ranges.len(), 1);
    assert_eq!(p.block.ranges[0].kind, DecorationKind::EditorialNote);
    assert!(p.block.text.starts_with("本文［＃"));
    let p = parse_aozora_line("ママ［＃「ママ」は太字］");
    assert!(p.diagnostics.is_empty());
    assert_eq!(p.block.ranges[0].kind, DecorationKind::Bold);
}

#[test]
fn invalid_editorial_scopes_keep_source_and_do_not_extract_internal_images() {
    for source in [
        "本文［＃「不在」はママ］",
        "本文［＃「」はママ］",
        "本文［＃「本文」は底本では「」］",
        "本文［＃ルビの「ざる」はママ］",
        "漢《よみ》［＃ルビの「別」は底本では「太字」］",
        "本文［＃「本文」はママ太字］",
        "本文［＃「本文」は底本では「［＃図（x.png）入る］」］",
        "本文［＃「本文」はママ",
        "本文［＃ルビの「よみ」は底本では「別」",
    ] {
        let (book, d) = import_aozora_text("", source);
        assert_eq!(d.len(), 1, "{source}: {d:?}");
        let Block::Paragraph(p) = &book.chapters[0].blocks[0] else {
            panic!()
        };
        assert!(p.text.contains("［＃"));
        assert_eq!(d[0].byte_offset, source.find("［＃").unwrap());
        assert!(export_epub(&book).is_ok());
    }
    let source = "本文［＃「本文」は底本では「<img src=\"x.png\">」］";
    let (book, d) = import_aozora_text("", source);
    assert!(d.is_empty());
    assert!(export_epub(&book).is_ok());
    assert!(!render_block(&book.chapters[0].blocks[0])
        .unwrap()
        .contains("<img"));
}

#[test]
fn iteration_aliases_unicode_and_coded_characters_use_one_atomic_scalar() {
    for (source, expected, pair) in [
        ("／＼", "〱", "〳〵"),
        ("／″＼", "〲", "〴〵"),
        ("〳〵", "〱", "〳〵"),
        ("〴〵", "〲", "〴〵"),
        ("〱", "〱", "〳〵"),
        ("〲", "〲", "〴〵"),
        ("※［＃くの字、U+3031］", "〱", "〳〵"),
    ] {
        let p = parse_aozora_line(&format!("前{source}後"));
        assert!(p.diagnostics.is_empty());
        assert_eq!(p.block.text, format!("前{expected}後"));
        let r = &p.block.ranges[0];
        assert_eq!((r.start, r.end), (1, 2));
        assert_eq!(r.kind, DecorationKind::IterationMark);
        let html = render_text_block(&p.block).unwrap();
        assert!(html.contains(&format!("class=\"iteration-glyph\">{pair}</span>")));
    }
    let p = parse_aozora_line("／ /＼ ／゛＼");
    assert_eq!(p.block.text, "／ /＼ ／゛＼");
    assert!(p.block.ranges.is_empty());
}

#[test]
fn literal_reading_caption_and_note_scopes_do_not_recurse() {
    let p = parse_aozora_line("《《／＼》》 漢《／″＼》 本文［＃「本文」は底本では「／＼」］");
    assert!(p.diagnostics.is_empty());
    assert!(!p
        .block
        .ranges
        .iter()
        .any(|r| r.kind == DecorationKind::IterationMark));
    assert_eq!(
        p.block
            .ranges
            .iter()
            .find(|r| r.kind == DecorationKind::Ruby)
            .unwrap()
            .value
            .as_deref(),
        Some("／″＼")
    );
    let (book, d) = import_aozora_text("", "［＃図（x.png）入る：／＼］");
    assert!(d.is_empty());
    let Block::Structured(StructuredBlock::Illustration { caption, .. }) =
        &book.chapters[0].blocks[0]
    else {
        panic!()
    };
    assert_eq!(caption.as_deref(), Some("\n＼")); // Existing caption separator semantics.
}

#[test]
fn iteration_ruby_decoration_warichu_and_editorial_boundaries_are_preserved() {
    for source in [
        "［＃太字］｜わく／＼《わくわく》［＃太字終わり］",
        "［＃割り注］漢／″＼［＃割り注終わり］",
        "［＃同行小見出し］／＼［＃同行小見出し終わり］後",
        "［＃割り注］語［＃「語」はママ］［＃割り注終わり］",
    ] {
        let p = parse_aozora_line(source);
        assert!(p.diagnostics.is_empty(), "{source}: {:?}", p.diagnostics);
        let html = render_text_block(&p.block).unwrap();
        assert!(html.contains("iteration-glyph") || html.contains("notes"));
    }
    let p = parse_aozora_line("｜語［＃「語」はママ］《よみ》");
    assert_eq!(p.diagnostics.len(), 1);
    assert!(p.block.text.contains("《よみ》"));
}

#[test]
fn original_utf8_positions_and_json_roundtrip_remain_stable() {
    let source = "𠀀／″＼語［＃「語」はママ］\r\n後／＼［＃未知］";
    let (book, d, lines) = import_aozora_with_lines("", source);
    assert_eq!(lines, vec![0, 1]);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].byte_offset, source.find("［＃未知］").unwrap());
    assert_eq!(
        serde_json::from_str::<Book>(&serde_json::to_string(&book).unwrap()).unwrap(),
        book
    );
    assert!(export_epub(&book).is_ok());
}

#[test]
fn malformed_iteration_models_are_rejected() {
    let p = parse_aozora_line("／＼");
    for (text, start, end) in [("〱", 0, 0), ("〳〵", 0, 2), ("語", 0, 1)] {
        let mut b = p.block.clone();
        b.text = text.into();
        b.ranges[0].start = start;
        b.ranges[0].end = end;
        assert_eq!(
            render_text_block(&b),
            Err(RenderError::InvalidIterationMark)
        );
    }
}
