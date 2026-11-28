use super::*;
#[test]
fn user_heading_with_inner_indent_preserves_both_and_source_line() {
    let source = "［＃中見出し］［＃４字下げ］序［＃中見出し終わり］";
    let (book, d, lines) = import_aozora_with_lines("", source);
    assert!(d.is_empty(), "{d:?}");
    assert_eq!(lines, [0]);
    assert!(matches!(
        &book.chapters[0].blocks[0],
        Block::Structured(StructuredBlock::Indent { em: 4, .. })
    ));
    let x = render_book_xhtml(&book).unwrap();
    assert!(x.contains("margin-inline-start:4em\"><h3"));
    assert!(x.contains(">序</h3>"));
    let nav = navigation::chapter_nodes(&book.chapters[0].blocks, "chapter.xhtml", &mut 0);
    assert_eq!(nav[0].title, "序");
}
#[test]
fn nested_layouts_and_heading_ranges_keep_content_and_diagnostics() {
    for source in [
        "［＃４字下げ］［＃中見出し］序［＃中見出し終わり］",
        "［＃ここから中見出し］\n［＃４字下げ］序\n［＃ここで中見出し終わり］",
        "［＃中見出し］［＃４字下げ］［＃１３字詰め］｜序章《じょしょう》［＃中見出し終わり］",
        "［＃中見出し］［＃2字下げ、折り返して1字下げ、地から3字上げ］［＃太字］序［＃太字終わり］［＃中見出し終わり］",
        "［＃ここから４字下げ］\n［＃中見出し］序［＃中見出し終わり］\n［＃ここで字下げ終わり］",
        "［＃１３字詰め］本文",
    ] {let (book,d)=import_aozora_text("",source);assert!(d.is_empty(),"{source}: {d:?}");let x=render_book_xhtml(&book).unwrap();assert!(!x.contains("［＃"),"{x}");assert_eq!(serde_json::from_str::<Book>(&serde_json::to_string(&book).unwrap()).unwrap(),book);}
    let source = "前😀\n［＃中見出し］［＃４字下げ］序［＃未知］［＃中見出し終わり］";
    let (book, d) = import_aozora_text("", source);
    assert_eq!(d[0].byte_offset, source.find("［＃未知］").unwrap());
    assert!(render_book_xhtml(&book).unwrap().contains("［＃未知］"));
}
#[test]
fn automatic_warichu_prefers_balanced_sentence_boundaries_and_avoids_bad_punctuation() {
    for (text, first, second) in [
        (
            "これは注釈です。続きの説明です。",
            "これは注釈です。",
            "続きの説明です。",
        ),
        ("あいう「えおか」きくけ", "あいう「えお", "か」きくけ"),
        ("abcd日本語日本語", "abcd日本", "語日本語"),
    ] {
        let parsed = parse_aozora_line(&format!("［＃割り注］{text}［＃割り注終わり］"));
        let x = render_text_block(&parsed.block).unwrap();
        assert!(x.contains(&format!("warichu-line\">{first}</span>")), "{x}");
        assert!(
            x.contains(&format!("warichu-line\">{second}</span>")),
            "{x}"
        );
        assert_eq!(parsed.block.text, text);
    }
}
#[test]
fn explicit_break_overrides_automatic_split_without_losing_ruby_or_bold() {
    let p=parse_aozora_line("前［＃割り注］［＃太字］短い［＃太字終わり］［＃改行］｜青空《あおぞら》の長い説明文［＃割り注終わり］後");
    assert!(p.diagnostics.is_empty(), "{:?}", p.diagnostics);
    let x = render_text_block(&p.block).unwrap();
    assert_eq!(x.matches("class=\"warichu-line\"").count(), 2);
    assert!(x.contains("class=\"bold\">短い"));
    assert!(x.contains("<ruby>青空<rt>あおぞら</rt></ruby>の長い説明文"));
}
