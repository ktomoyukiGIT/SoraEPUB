use super::*;
#[test]
fn separators_and_alignment_roundtrip_and_preserve_source_positions() {
    let source = include_str!("../../../../tests/fixtures/separators_alignment.txt");
    let input: app::ManuscriptInput = serde_json::from_value(
        serde_json::json!({"title":"配置","identifier":"urn:test:alignment","writing_mode":"vertical_rl","source":source}),
    )
    .unwrap();
    let p = app::preview(&input).unwrap();
    assert!(p.diagnostics.is_empty(), "{:?}", p.diagnostics);
    assert_eq!(&p.block_lines[..3], &[0, 1, 2]);
    assert!(p.source_map[..3].iter().all(Vec::is_empty));
    assert_eq!(p.source_map.len(), p.block_lines.len());
    for css in ["solid", "dashed", "dotted"] {
        assert!(p.xhtml.contains(&format!("separator-{css}")));
    }
    for css in ["start", "end", "center", "justify"] {
        assert!(p.xhtml.contains(&format!("text-align:{css}")));
    }
    assert!(p.xhtml.contains("<ruby>"));
    assert!(serde_json::to_string(&p.navigation).unwrap().contains("山"));
    let encoded = serde_json::to_string(&p.book).unwrap();
    assert_eq!(p.book, serde_json::from_str::<Book>(&encoded).unwrap());
    assert!(export_epub(&p.book).is_ok());
}
#[test]
fn invalid_separator_notes_are_preserved_at_original_utf8_offsets() {
    for note in [
        "［＃区切り線、実線、０字］",
        "［＃区切り線、破線、65536字］",
        "［＃区切り線、二重線、10字］",
        "［＃区切り線、点線、1.5字］",
        "［＃区切り線、実線、10字、中央］",
    ] {
        let source = format!("あ\n{note}\n後");
        let (book, d) = import_aozora_text("", &source);
        assert!(d.iter().any(|d| d.byte_offset == "あ\n".len()), "{d:?}");
        assert!(render_book_xhtml(&book).unwrap().contains(note));
    }
    let (book, d) = import_aozora_text("", "前［＃区切り線、実線、10字］後");
    assert!(!d.is_empty());
    assert!(!render_book_xhtml(&book).unwrap().contains("<hr"));
    let invalid: Block = StructuredBlock::Separator {
        style: SeparatorStyle::Solid,
        length_em: 0,
    }
    .into();
    assert!(render_block(&invalid).is_err());
}
#[test]
fn aligned_images_still_require_assets_and_notes_keep_their_links() {
    let source = "［＃ここから中央揃え］\n［＃図（art.gif）入る］\n本文［＃注参照：n1］\n［＃ここで中央揃え終わり］\n［＃ここから脚注：n1］\n説明\n［＃ここで脚注終わり］";
    let (book, d) = import_aozora_text("", source);
    assert!(d.is_empty(), "{d:?}");
    assert!(matches!(
        export_epub(&book),
        Err(RenderError::MissingAsset(_))
    ));
    assert!(render_book_xhtml(&book)
        .unwrap()
        .contains("href=\"#note-n1\""));
}
