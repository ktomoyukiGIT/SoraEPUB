use super::*;
#[test]
fn compound_note_creates_one_layout_and_one_closing_note_is_enough() {
    let source="前\n［＃ここから２字下げ、折り返して３字下げ、地から２字上げ］\n段落の本文\n次の行\n［＃ここで字下げ終わり］\n後";
    let (book, diagnostics, lines) = import_aozora_with_lines("", source);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(lines, vec![0, 2, 3, 5]);
    match &book.chapters[0].blocks[1] {
        Block::Structured(StructuredBlock::ParagraphLayout {
            first_em,
            rest_em,
            end_em,
            measure_em,
            blocks,
        }) => {
            assert_eq!((*first_em, *rest_em, *end_em, *measure_em), (2, 3, 2, None));
            assert_eq!(blocks.len(), 2);
            assert!(matches!(&blocks[0], Block::Paragraph(_)));
        }
        other => panic!("{other:?}"),
    }
    for mode in [WritingMode::VerticalRl, WritingMode::HorizontalTb] {
        let html = render_chapter_xhtml(&book.chapters[0], mode).unwrap();
        assert!(
            html.contains("padding-inline-start:3em;padding-inline-end:2em;--first-indent:-1em")
        );
        assert_eq!(html.matches("class=\"paragraph-layout\"").count(), 1);
    }
    assert_eq!(
        serde_json::from_str::<Book>(&serde_json::to_string(&book).unwrap()).unwrap(),
        book
    );
}
#[test]
fn measure_and_images_inside_compound_layout_are_supported() {
    let (book,diags)=import_aozora_text("", "［＃ここから改行天付き、折り返して２字下げ、地から1字上げ、２０字詰め］\n［＃図（cat.png）入る］\n［＃ここで配置終わり］");
    assert!(diags.is_empty(), "{diags:?}");
    assert!(!render_book_xhtml(&book)
        .unwrap()
        .contains("inline-size:23em"));
    assert_eq!(
        export_epub(&book),
        Err(RenderError::MissingAsset("cat.png".into()))
    );
    assert!(export_epub_with_assets(
        &book,
        &[EpubAsset {
            path: "cat.png".into(),
            media_type: "image/png".into(),
            data: vec![1],
            cover: false
        }]
    )
    .is_ok());
}
#[test]
fn invalid_components_are_not_partially_applied() {
    for note in [
        "２字下げ、未知",
        "２字下げ、３字下げ",
        "２字下げ、０字詰め",
        "２字下げ、太字",
        "２字下げ、地から999999字上げ",
    ] {
        let (book, diags) = import_aozora_text("", &format!("［＃ここから{note}］\n本文"));
        assert_eq!(diags.len(), 1, "{note}: {diags:?}");
        assert!(matches!(&book.chapters[0].blocks[0], Block::Paragraph(_)));
        assert!(render_book_xhtml(&book).unwrap().contains(note));
    }
    let (book, diags) = import_aozora_text("", "［＃2字下げ、地から2字上げ］本文");
    assert!(diags.is_empty());
    assert!(matches!(
        &book.chapters[0].blocks[0],
        Block::Structured(StructuredBlock::ParagraphLayout { .. })
    ));
}
