use super::*;
#[test]
fn all_named_emphasis_shapes_and_line_styles_retain_values() {
    for (name, value) in [
        ("白ゴマ傍点", "open-sesame"),
        ("丸傍点", "circle"),
        ("白丸傍点", "open-circle"),
        ("黒三角傍点", "triangle"),
        ("白三角傍点", "open-triangle"),
        ("二重丸傍点", "double-circle"),
        ("蛇の目傍点", "fisheye"),
        ("ばつ傍点", "cross"),
    ] {
        let parsed = parse_aozora_line(&format!("字［＃「字」に{name}］"));
        assert!(
            parsed.diagnostics.is_empty(),
            "{name}: {:?}",
            parsed.diagnostics
        );
        assert_eq!(parsed.block.ranges[0].value.as_deref(), Some(value));
        assert!(render_text_block(&parsed.block)
            .unwrap()
            .contains(&format!("emphasis-{value}")));
    }
    for (name, value) in [
        ("二重傍線", "double"),
        ("鎖線", "dotted"),
        ("破線", "dashed"),
        ("波線", "wavy"),
    ] {
        let parsed = parse_aozora_line(&format!("［＃{name}］線［＃{name}終わり］"));
        assert!(parsed.diagnostics.is_empty());
        assert_eq!(parsed.block.ranges[0].value.as_deref(), Some(value));
        assert!(render_text_block(&parsed.block)
            .unwrap()
            .contains(&format!("underline-{value}")));
    }
}
#[test]
fn left_side_notes_and_multiline_ranges_keep_shape_and_position() {
    let (book,diags)=import_aozora_text("", "［＃ここから左に白丸傍点］\n猫《ねこ》\n次\n［＃ここで左に白丸傍点終わり］\n線［＃「線」の左に二重傍線］");
    assert!(diags.is_empty(), "{diags:?}");
    let html = render_book_xhtml(&book).unwrap();
    assert!(html.contains("emphasis-open-circle"));
    assert!(html.contains("emphasis-left"));
    assert!(html.contains("underline-double underline-left"));
    assert_eq!(html.matches("<rt>ねこ</rt>").count(), 1);
    assert_eq!(
        serde_json::from_str::<Book>(&serde_json::to_string(&book).unwrap()).unwrap(),
        book
    );
}
#[test]
fn target_words_do_not_override_annotation_kind() {
    let parsed = parse_aozora_line("傍点［＃「傍点」は太字］太字［＃「太字」に波線］");
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(parsed.block.ranges[0].kind, DecorationKind::Bold);
    assert_eq!(parsed.block.ranges[1].kind, DecorationKind::Underline);
    assert_eq!(parsed.block.ranges[1].value.as_deref(), Some("wavy"));
}
#[test]
fn wrong_shape_end_and_unknown_shapes_are_retained_and_diagnosed() {
    let (book, diags) = import_aozora_text(
        "",
        "［＃ここから白丸傍点］\n本文\n［＃ここで黒三角傍点終わり］\n字［＃「字」に未知の傍点］",
    );
    assert_eq!(diags.len(), 3, "{diags:?}");
    let html = render_book_xhtml(&book).unwrap();
    assert!(html.contains("黒三角傍点終わり") && html.contains("未知の傍点"));
}
