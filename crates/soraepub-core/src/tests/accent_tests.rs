use super::*;

#[test]
fn official_examples_and_longest_ligatures() {
    let p = parse_aozora_line("〔E'tude〕 〔A`〕 〔O^〕 La 〔pense'e〕 doit remplir toute l'existence. jusqu'〔a`〕 presqu'〔i^le〕 〔ae& AE& oe& OE& s& a&〕");
    assert_eq!(
        p.block.text,
        "Étude À Ô La pensée doit remplir toute l'existence. jusqu'à presqu'île æ Æ œ Œ ß å"
    );
    assert!(p.diagnostics.is_empty());
    // Official notation is mechanical; narrowing the scope avoids u' ambiguity.
    assert_eq!(
        parse_aozora_line("〔qu'on〕 qu'〔on〕").block.text,
        "qúon qu'〔on〕"
    );
}

#[test]
fn ordinary_brackets_and_unlisted_forms_are_not_guessed() {
    let source = "〔本全集第一巻所収〕 〔plain〕 〔q^ H/ Y:〕 E'tude A` 〔E’tude〕";
    let p = parse_aozora_line(source);
    assert_eq!(p.block.text, source);
    assert!(p.diagnostics.is_empty());
    assert_eq!(parse_aozora_line("〔猫《ねこ》〕").block.text, "〔猫〕");
}

#[test]
fn unsupported_scopes_are_atomic_and_keep_later_offsets() {
    for raw in [
        "〔前e'後〕",
        "〔e' 〔A`〕〕",
        "〔e'［＃太字］x［＃太字終わり］〕",
        "〔e'|x〕",
        "〔e'\t〕",
    ] {
        let source = format!("𠀀{raw}後［＃未知］");
        let p = parse_aozora_line(&source);
        assert_eq!(p.block.text, source);
        assert!(p.block.ranges.is_empty());
        assert_eq!(p.diagnostics.len(), 2, "{raw}");
        assert_eq!(p.diagnostics[0].byte_offset, '𠀀'.len_utf8());
        assert_eq!(
            p.diagnostics[1].byte_offset,
            source.find("［＃未知］").unwrap()
        );
    }
    let source = "前〔e'後［＃未知］";
    let p = parse_aozora_line(source);
    assert_eq!(p.block.text, source);
    assert_eq!(p.diagnostics.len(), 1);
    assert_eq!(p.diagnostics[0].byte_offset, '前'.len_utf8());
}

#[test]
fn ruby_decoration_heading_and_literal_scopes() {
    let p = parse_aozora_line("前［＃太字］｜〔E'tude〕《エチュード》［＃太字終わり］後");
    let reference = parse_aozora_line("前［＃太字］｜Étude《エチュード》［＃太字終わり］後");
    assert!(p.diagnostics.is_empty());
    assert_eq!(p.block.text, reference.block.text);
    assert_eq!(p.block.ranges, reference.block.ranges);
    assert_eq!(
        render_text_block(&p.block).unwrap(),
        render_text_block(&reference.block).unwrap()
    );
    let p = parse_aozora_line("《《〔E'tude〕》》｜字《〔e'〕》");
    assert_eq!(p.block.text, "《〔E'tude〕》字");
    assert_eq!(p.block.ranges[0].value.as_deref(), Some("〔e'〕"));
    let (book, d) = import_aozora_text("", "〔E'tude〕［＃「Étude」は中見出し］");
    assert!(d.is_empty());
    assert!(render_book_xhtml(&book)
        .unwrap()
        .contains("<h3 id=\"toc-middle-1\">Étude</h3>"));
    let p = parse_aozora_line("［＃左にルビ付き］〔E'tude〕［＃左に「study」のルビ付き終わり］");
    assert!(p.diagnostics.is_empty());
    assert_eq!(p.block.text, "Étude");
    assert_eq!(p.block.ranges[0].end, 5);
}

#[test]
fn crlf_source_lines_multiline_decoration_and_unclosed_scope() {
    let source =
        "［＃ここから太字］\r\n〔E'tude〕\r\n𠀀〔e'\r\n後［＃未知］\r\n［＃ここで太字終わり］";
    let original = source.to_owned();
    let (book, d, lines) = import_aozora_with_lines("", source);
    assert_eq!(lines, vec![1, 2, 3]);
    assert_eq!(d.len(), 2);
    assert_eq!(d[0].byte_offset, source.find("〔e'").unwrap());
    assert_eq!(d[1].byte_offset, source.find("［＃未知］").unwrap());
    let xhtml = render_book_xhtml(&book).unwrap();
    assert!(xhtml.contains("Étude"));
    assert!(xhtml.contains("𠀀〔e&#39;"));
    assert!(!export_epub(&book).unwrap().is_empty());
    assert_eq!(source, original);
}

#[test]
fn unsupported_inline_image_is_not_extracted_from_accent_scope() {
    let source = "前〔e'<img src=\"cat.png\">〕後［＃未知］";
    let (book, d, lines) = import_aozora_with_lines("", source);
    assert_eq!(lines, vec![0]);
    assert_eq!(d.len(), 2);
    assert_eq!(d[0].byte_offset, source.find('〔').unwrap());
    assert_eq!(d[1].byte_offset, source.find("［＃未知］").unwrap());
    let xhtml = render_book_xhtml(&book).unwrap();
    assert!(xhtml.contains("&lt;img"));
    assert!(!xhtml.contains("<img"));
    assert!(!export_epub(&book).unwrap().is_empty());
}

#[test]
fn fixture_exports_and_keeps_line_mapping() {
    let source = include_str!("../../../../tests/fixtures/accents.txt");
    let (book, d, lines) = import_aozora_with_lines("", source);
    assert!(d.is_empty(), "{d:?}");
    assert_eq!(lines, vec![0, 1, 2, 3, 4]);
    assert!(!export_epub(&book).unwrap().is_empty());
}
