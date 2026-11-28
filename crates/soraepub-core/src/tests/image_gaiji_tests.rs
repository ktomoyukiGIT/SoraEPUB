use super::*;
const RAW: &str = "※［＃画像外字（gaiji/mark.png）：丸に十字］";

#[test]
fn inline_model_keeps_original_note_and_one_scalar_with_json_roundtrip() {
    let parsed = parse_aozora_line(&format!("前{RAW}後{RAW}"));
    assert!(parsed.diagnostics.is_empty());
    assert_eq!(parsed.block.text, "前※後※");
    assert_eq!(parsed.block.ranges.len(), 2);
    assert_eq!(
        (parsed.block.ranges[0].start, parsed.block.ranges[0].end),
        (1, 2)
    );
    assert_eq!(
        parsed.block.ranges[0].kind,
        DecorationKind::GaijiImage {
            path: "gaiji/mark.png".into(),
            alt: "丸に十字".into(),
            source: RAW.into(),
        }
    );
    let json = serde_json::to_string(&parsed.block).unwrap();
    assert!(json.contains("gaiji_image"));
    assert_eq!(
        serde_json::from_str::<TextBlock>(&json).unwrap(),
        parsed.block
    );
    assert!(serde_json::from_str::<TextBlock>(r#"{"text":"旧本文","ranges":[]}"#).is_ok());
}

#[test]
fn ruby_paired_ruby_decorations_and_heading_keep_single_image() {
    for source in [
        format!("［＃太字］｜前{RAW}後《よみ》［＃太字終わり］"),
        format!("［＃左にルビ付き］前{RAW}後［＃左に「よみ」のルビ付き終わり］"),
        format!("［＃窓小見出し］前{RAW}後［＃窓小見出し終わり］続き"),
        format!("［＃割り注］前{RAW}後［＃割り注終わり］"),
    ] {
        let parsed = parse_aozora_line(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let html = render_text_block(&parsed.block).unwrap();
        assert_eq!(html.matches("<img class=\"gaiji\"").count(), 1, "{html}");
        assert!(!html.contains("画像外字"));
        assert!(!html.contains("<figure"));
    }
}

#[test]
fn invalid_candidates_are_atomic_and_keep_original_utf8_offsets() {
    for raw in [
        "※［＃画像外字（../bad.png）：説明］",
        "※［＃画像外字（/bad.png）：説明］",
        "※［＃画像外字（https://a/b.png）：説明］",
        "※［＃画像外字（字.png）：説明］",
        "※［＃画像外字（bad.svg）：説明］",
        "※［＃画像外字（bad.png）： ］",
        "※［＃画像外字（bad.png）］",
        "※［＃画像外字（bad.png）：説［＃太字］明］",
        "※［＃画像外字（bad.png）：説《よみ》明］",
        "※［＃画像外字（bad.png）：説\t明］",
        "※［＃画像外字（bad.png）：説明",
    ] {
        let source = format!("𠀀{raw}");
        let parsed = parse_aozora_line(&source);
        assert_eq!(parsed.block.text, source);
        assert!(parsed.block.ranges.is_empty());
        assert_eq!(parsed.diagnostics.len(), 1);
        assert_eq!(parsed.diagnostics[0].byte_offset, '𠀀'.len_utf8());
    }
}

#[test]
fn source_splitting_does_not_extract_images_from_rejected_or_literal_scopes() {
    for source in [
        "前※［＃画像外字（bad.svg）：［＃図（art.png）入る］］後",
        "前※［＃画像外字（bad.svg）：<img src=\"art.png\">］後",
        "前※［＃画像外字（bad.svg）：<img src=\"art.png\">",
    ] {
        let (book, diagnostics) = import_aozora_text("", source);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(book.chapters[0].blocks.len(), 1);
        let Block::Paragraph(block) = &book.chapters[0].blocks[0] else {
            panic!()
        };
        assert_eq!(block.text, source);
        assert!(export_epub(&book).is_ok());
    }
    let (book, diagnostics) = import_aozora_text("", &format!("《《{RAW}》》"));
    assert!(diagnostics.is_empty());
    let html = render_block(&book.chapters[0].blocks[0]).unwrap();
    assert!(html.contains(RAW));
    assert!(!html.contains("<img"));
}

#[test]
fn crlf_lines_offsets_and_unresolved_standard_gaiji_are_preserved() {
    let source = format!("前{RAW}後\r\n𠀀※［＃形の説明、135-8］［＃未知］");
    let (_, diagnostics, lines) = import_aozora_with_lines("", &source);
    assert_eq!(lines, vec![0, 1]);
    assert_eq!(diagnostics.len(), 2);
    assert_eq!(diagnostics[0].byte_offset, source.find("※［＃形").unwrap());
    assert_eq!(
        diagnostics[1].byte_offset,
        source.find("［＃未知］").unwrap()
    );
}

#[test]
fn export_requires_images_in_heading_and_nested_blocks_and_packages_once() {
    let source =
        format!("{RAW}［＃中見出し］\n［＃ここから2字下げ］\n{RAW}\n［＃ここで字下げ終わり］");
    let (mut book, diagnostics) = import_aozora_text("", &source);
    assert!(diagnostics.is_empty());
    assert_eq!(
        export_epub(&book),
        Err(RenderError::MissingAsset("gaiji/mark.png".into()))
    );
    let asset = EpubAsset {
        path: "gaiji/mark.png".into(),
        media_type: "image/png".into(),
        data: vec![1, 2, 3],
        cover: false,
    };
    for mode in [WritingMode::VerticalRl, WritingMode::HorizontalTb] {
        book.writing_mode = mode;
        let data = export_epub_with_assets(&book, std::slice::from_ref(&asset)).unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(data)).unwrap();
        assert!(zip.by_name("OEBPS/images/gaiji/mark.png").is_ok());
        let mut chapter = String::new();
        std::io::Read::read_to_string(
            &mut zip.by_name("OEBPS/text/chapter1.xhtml").unwrap(),
            &mut chapter,
        )
        .unwrap();
        assert_eq!(chapter.matches("class=\"gaiji\"").count(), 2);
        assert_eq!(
            zip.file_names()
                .filter(|n| *n == "OEBPS/images/gaiji/mark.png")
                .count(),
            1
        );
    }
}

#[test]
fn malformed_direct_models_and_duplicate_objects_are_rejected() {
    let parsed = parse_aozora_line(RAW);
    for (start, end, text) in [(0, 0, "※"), (0, 2, "※※"), (0, 1, "猫")] {
        let mut block = parsed.block.clone();
        block.text = text.into();
        block.ranges[0].start = start;
        block.ranges[0].end = end;
        assert_eq!(
            render_text_block(&block),
            Err(RenderError::InvalidGaijiImage)
        );
    }
    let mut block = parsed.block;
    block.ranges.push(block.ranges[0].clone());
    assert_eq!(
        render_text_block(&block),
        Err(RenderError::InvalidGaijiImage)
    );
}

#[test]
fn alt_is_escaped_and_metadata_is_checked_without_recursive_parsing() {
    let raw = "※［＃画像外字（glyph.GIF）：<&\"'：／説明］";
    let mut parsed = parse_aozora_line(raw);
    assert!(parsed.diagnostics.is_empty());
    let html = render_text_block(&parsed.block).unwrap();
    assert!(html.contains("alt=\"&lt;&amp;&quot;&#39;：／説明\""));
    if let DecorationKind::GaijiImage { path, .. } = &mut parsed.block.ranges[0].kind {
        *path = "../bad.png".into();
    }
    assert!(matches!(
        render_text_block(&parsed.block),
        Err(RenderError::InvalidAssetPath(_))
    ));
}
