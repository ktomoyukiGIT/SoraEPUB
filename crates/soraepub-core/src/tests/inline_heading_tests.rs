use super::*;

#[test]
fn window_rows_preserve_legacy_default_and_accept_three_line_extension() {
    for (prefix, value, lines) in [("", "3", 2), ("2行取り", "3", 2), ("３行取り", "3:3", 3)]
    {
        for source in [
            format!("［＃{prefix}窓中見出し］朝の庭［＃{prefix}窓中見出し終わり］本文。"),
            format!("朝の庭［＃「朝の庭」は{prefix}窓中見出し］本文。"),
        ] {
            let parsed = parse_aozora_line(&source);
            assert!(
                parsed.diagnostics.is_empty(),
                "{source}: {:?}",
                parsed.diagnostics
            );
            assert_eq!(parsed.block.ranges[0].value.as_deref(), Some(value));
            let html = render_text_block(&parsed.block).unwrap();
            assert!(html.contains(&format!("--window-lines:{lines}")));
            assert!(html.contains("window-heading-content inline-heading-level-3"));
            let input: crate::app::ManuscriptInput = serde_json::from_value(serde_json::json!({
                "source": source, "title": "窓見出し確認", "identifier": "urn:uuid:window-test",
                "writing_mode": "vertical_rl"
            }))
            .unwrap();
            let json = serde_json::to_string(&parsed.block).unwrap();
            assert_eq!(
                serde_json::from_str::<TextBlock>(&json).unwrap(),
                parsed.block
            );
            let preview = crate::app::preview(&input).unwrap();
            assert_eq!(preview.navigation.len(), 1);
            assert!(serde_json::to_string(&preview.navigation)
                .unwrap()
                .contains("朝の庭"));
            let epub = crate::app::export(&input).unwrap();
            let mut zip = zip::ZipArchive::new(std::io::Cursor::new(epub)).unwrap();
            let mut css = String::new();
            use std::io::Read;
            zip.by_name("OEBPS/styles/book.css")
                .unwrap()
                .read_to_string(&mut css)
                .unwrap();
            assert_eq!(css, crate::render::BOOK_CSS);
            let mut xhtml = String::new();
            zip.by_name("OEBPS/text/chapter1.xhtml")
                .unwrap()
                .read_to_string(&mut xhtml)
                .unwrap();
            assert!(xhtml.contains(&format!("--window-lines:{lines}")));
            assert!(xhtml.contains("id=\"toc-middle-"));
        }
    }
    for source in [
        "［＃4行取り窓中見出し］題［＃4行取り窓中見出し終わり］",
        "［＃3行取り窓中見出し］題［＃窓中見出し終わり］",
    ] {
        let parsed = parse_aozora_line(source);
        assert!(!parsed.diagnostics.is_empty());
        assert!(parsed.block.text.contains("［＃"));
    }
}

#[test]
fn all_levels_support_target_and_paired_form_without_losing_following_body() {
    for form in ["同行", "窓"] {
        for (size, level) in [("大", "2"), ("中", "3"), ("小", "4")] {
            for source in [
                format!("前。題《だい》［＃「題」は{form}{size}見出し］　本文。"),
                format!(
                    "前。［＃{form}{size}見出し］題《だい》［＃{form}{size}見出し終わり］　本文。"
                ),
            ] {
                let parsed = parse_aozora_line(&source);
                assert!(
                    parsed.diagnostics.is_empty(),
                    "{source}: {:?}",
                    parsed.diagnostics
                );
                assert_eq!(parsed.block.text, "前。題　本文。");
                let html = render_text_block(&parsed.block).unwrap();
                assert_eq!(html.matches("role=\"heading\"").count(), 1);
                assert!(html.contains(&format!("aria-level=\"{level}\"")));
                assert!(html.contains("<rt>だい</rt>"));
                assert!(html.ends_with("　本文。"));
                let json = serde_json::to_string(&parsed.block).unwrap();
                assert_eq!(
                    serde_json::from_str::<TextBlock>(&json).unwrap(),
                    parsed.block
                );
            }
        }
    }
}

#[test]
fn fixture_keeps_one_block_per_source_line_and_indent_container() {
    let (book, diagnostics, lines) = import_aozora_with_lines(
        "",
        include_str!("../../../../tests/fixtures/inline_headings.txt"),
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(lines, vec![0, 1, 2, 3]);
    assert_eq!(book.chapters[0].blocks.len(), 4);
    assert!(matches!(
        &book.chapters[0].blocks[1],
        Block::Structured(StructuredBlock::Indent { em: 2, .. })
    ));
    for mode in [WritingMode::VerticalRl, WritingMode::HorizontalTb] {
        let html = render_chapter_xhtml(&book.chapters[0], mode).unwrap();
        assert_eq!(html.matches("role=\"heading\"").count(), 4);
    }
    export_epub(&book).unwrap();
}

#[test]
fn wrong_level_end_missing_target_and_unknown_style_stay_diagnostic() {
    for source in [
        "［＃同行大見出し］題［＃同行中見出し終わり］",
        "本文［＃「存在しない」は窓中見出し］",
        "本文［＃「本文」は同行特大見出し］",
    ] {
        let parsed = parse_aozora_line(source);
        assert!(!parsed.diagnostics.is_empty());
        assert!(parsed.block.text.contains("［＃"));
    }
}

#[test]
fn crossing_ruby_and_overlapping_headings_render_as_plain_bold_with_diagnostics() {
    for source in [
        "｜甲乙《こうおつ》［＃「乙」は窓中見出し］",
        "題［＃「題」は同行大見出し］［＃「題」は窓中見出し］",
        "［＃割り注］題［＃「題」は窓中見出し］［＃割り注終わり］",
    ] {
        let parsed = parse_aozora_line(source);
        assert!(!parsed.diagnostics.is_empty(), "{source}");
        let html = render_text_block(&parsed.block).unwrap();
        assert!(!html.contains("role=\"heading\""));
        assert!(html.contains("bold"));
        let paragraph = render_block(&Block::Paragraph(parsed.block)).unwrap();
        assert!(!paragraph.contains("has-window-heading"));
    }
}

#[test]
fn repeated_targets_use_latest_occurrence_and_multiline_scope_is_reported() {
    let parsed = parse_aozora_line("題、題［＃「題」は同行中見出し］続き");
    assert!(parsed.diagnostics.is_empty());
    assert_eq!(parsed.block.ranges[0].start, 2);
    let (book, diagnostics, lines) =
        import_aozora_with_lines("", "［＃窓中見出し］甲\n乙［＃窓中見出し終わり］本文");
    assert_eq!(lines, vec![0, 1]);
    assert!(diagnostics.iter().any(|d| d.message.contains("原稿行ごと")));
    assert_eq!(book.chapters[0].blocks.len(), 2);
}
