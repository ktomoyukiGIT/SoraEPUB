use super::*;
#[test]
fn balanced_warichu_preserves_text_ranges_and_surrounding_prose() {
    let parsed = parse_aozora_line("前［＃割り注］あいうえお［＃割り注終わり］後");
    assert!(parsed.diagnostics.is_empty());
    assert_eq!(parsed.block.text, "前あいうえお後");
    assert_eq!(parsed.block.ranges[0].start, 1);
    let html = render_text_block(&parsed.block).unwrap();
    assert_eq!(html,"前<span class=\"warichu\"><span class=\"warichu-content\"><span class=\"warichu-line\">あいう</span><span class=\"warichu-line\">えお</span></span></span>後");
}
#[test]
fn explicit_breaks_and_decorations_work_inside_warichu() {
    let parsed = parse_aozora_line(
        "（［＃割り注］東側［＃改行］西側［＃「西側」は太字］［＃割り注終わり］）",
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(parsed.block.text, "（東側\n西側）");
    let html = render_text_block(&parsed.block).unwrap();
    assert!(html.contains("warichu-line\">東側</span>"));
    assert!(html.contains("class=\"bold\">西側</span>"));
    assert!(html.starts_with('（') && html.ends_with('）'));
    assert_eq!(html.matches('（').count(), 1);
}
#[test]
fn ruby_bases_are_not_split_and_combining_marks_stay_with_base() {
    let parsed =
        parse_aozora_line("［＃割り注］｜青空文庫《あおぞらぶんこ》の注［＃割り注終わり］");
    assert!(parsed.diagnostics.is_empty());
    let html = render_text_block(&parsed.block).unwrap();
    assert_eq!(html.matches("<rt>").count(), 1);
    assert!(html.contains("<ruby>青空文庫<rt>"));
    let parsed = parse_aozora_line("［＃割り注］ab\u{0301}c［＃割り注終わり］");
    assert!(render_text_block(&parsed.block)
        .unwrap()
        .contains("warichu-line\">ab\u{0301}</span>"));
}
#[test]
fn right_left_small_and_superscript_start_end_forms_render() {
    let parsed = parse_aozora_line(
        "前（１）［＃「（１）」は行右小書き］と［＃行左小書き］（２）［＃行左小書き終わり］後",
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let html = render_text_block(&parsed.block).unwrap();
    assert!(html.contains("class=\"superscript\">（１）"));
    assert!(html.contains("class=\"subscript\">（２）"));
    let parsed=parse_aozora_line("x［＃上付き小文字］2［＃上付き小文字終わり］とH［＃下付き小文字］2［＃下付き小文字終わり］O");
    assert!(parsed.diagnostics.is_empty());
    assert_eq!(parsed.block.ranges.len(), 2);
}
#[test]
fn complex_or_malformed_notes_are_diagnosed_without_losing_text() {
    let parsed = parse_aozora_line("［＃割り注］青［＃割り注終わり］空《あおぞら》");
    assert_eq!(parsed.diagnostics.len(), 1);
    let html = render_text_block(&parsed.block).unwrap();
    assert!(html.contains("<rt>あおぞら</rt>"));
    assert!(html.contains("warichu-fallback"));
    let parsed = parse_aozora_line("本文［＃改行］後［＃行右小書き終わり］");
    assert_eq!(parsed.diagnostics.len(), 2);
    assert!(parsed.block.text.contains("［＃改行］"));
}
