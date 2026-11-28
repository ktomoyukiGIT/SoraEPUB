use super::*;
#[test]
fn measure_box_and_ground_alignment_share_one_nested_document() {
    let source="前\n［＃ここから地付き揃え］\n［＃ここから１２字詰め］\n［＃ここから罫囲み］\n猫《ねこ》の文章です。\n次の行。\n［＃ここで罫囲み終わり］\n［＃ここで字詰め終わり］\n［＃ここで地付き揃え終わり］\n後";
    let (book, diagnostics, lines) = import_aozora_with_lines("", source);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(lines, vec![0, 4, 5, 9]);
    for mode in [WritingMode::VerticalRl, WritingMode::HorizontalTb] {
        let html = render_chapter_xhtml(&book.chapters[0], mode).unwrap();
        assert!(html.contains("inline-size:12em"));
        assert_eq!(html.matches("class=\"boxed-block\"").count(), 1);
        assert!(html.contains("<ruby>猫<rt>ねこ</rt></ruby>"));
        assert!(html.contains("<p>後</p>"));
        assert!(!html.contains("［＃"));
    }
    assert_eq!(
        serde_json::from_str::<Book>(&serde_json::to_string(&book).unwrap()).unwrap(),
        book
    );
}
#[test]
fn horizontal_blocks_and_canonical_inline_spans_are_distinct() {
    let (book, diagnostics, lines) = import_aozora_with_lines(
        "",
        "縦の本文\n［＃ここから横組み］\n式 A+B=123\n［＃ここで横組み終わり］\n縦の続き",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(lines, vec![0, 2, 4]);
    assert!(matches!(
        &book.chapters[0].blocks[1],
        Block::Structured(StructuredBlock::Horizontal { .. })
    ));
    let html = render_book_xhtml(&book).unwrap();
    assert!(html.contains("class=\"horizontal-block\""));
    let parsed = parse_aozora_line(
        "前［＃罫囲み］囲み［＃罫囲み終わり］と［＃縦中横］12［＃縦中横終わり］後",
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let html = render_text_block(&parsed.block).unwrap();
    assert!(html.contains("class=\"frame\">囲み"));
    assert!(html.contains("class=\"tcy\">12"));
    let (book, diagnostics) = import_aozora_text(
        "",
        "［＃罫囲み］囲み［＃罫囲み終わり］後\n［＃横組み］A+B［＃横組み終わり］終",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let html = render_book_xhtml(&book).unwrap();
    assert!(html.contains("<span class=\"frame\">囲み</span>後"));
    assert!(html.contains("<span class=\"inline-horizontal\">A+B</span>終"));
    assert!(!html.contains("boxed-block"));
}
#[test]
fn images_remain_required_inside_all_new_containers() {
    let (book,diagnostics)=import_aozora_text("", "［＃ここから横組み］\n［＃ここから２０字詰め］\n［＃ここから罫囲み］\n［＃図（cat.png）入る］\n［＃ここで罫囲み終わり］\n［＃ここで字詰め終わり］\n［＃ここで横組み終わり］");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(
        export_epub(&book),
        Err(RenderError::MissingAsset("cat.png".into()))
    );
    assert!(export_epub_with_assets(
        &book,
        &[EpubAsset {
            path: "cat.png".into(),
            media_type: "image/png".into(),
            data: vec![1, 2],
            cover: false
        }]
    )
    .is_ok());
}
#[test]
fn malformed_measures_and_mismatched_endings_are_preserved() {
    let (book, diagnostics) = import_aozora_text(
        "",
        "［＃ここから０字詰め］\n本文\n［＃ここから罫囲み］\n次\n［＃ここで横組み終わり］",
    );
    assert_eq!(diagnostics.len(), 3, "{diagnostics:?}");
    let html = render_book_xhtml(&book).unwrap();
    assert!(html.contains("０字詰め") && html.contains("横組み終わり"));
    assert_eq!(
        render_block(
            &StructuredBlock::LineMeasure {
                em: 0,
                blocks: vec![]
            }
            .into()
        ),
        Err(RenderError::InvalidLineMeasure)
    );
}
