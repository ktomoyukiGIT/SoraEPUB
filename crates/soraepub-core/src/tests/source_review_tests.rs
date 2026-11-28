use super::*;
fn preview(source: &str) -> app::PreviewOutput {
    let input=serde_json::from_value(serde_json::json!({"title":"境界確認","identifier":"urn:test:review","source":source,"writing_mode":"vertical_rl"})).unwrap();
    app::preview(&input).unwrap()
}
fn scopes() -> [(&'static str, &'static str, &'static str); 4] {
    [
        ("表", "表", "甲\t乙"),
        ("表、先頭行は見出し", "表", "見出し\t内容\n甲\t乙"),
        ("箇条書き", "箇条書き", "甲\n乙"),
        ("キャプション", "キャプション", "甲\n乙"),
    ]
}
#[test]
fn form_feed_after_scope_opening_preserves_marker_and_page_break_without_panicking() {
    for (opening, closing, body) in scopes() {
        let source = format!("［＃ここから{opening}］\u{c}{body}\n［＃ここで{closing}終わり］\n後");
        let p = preview(&source);
        assert!(!p.diagnostics.is_empty());
        assert!(p.xhtml.contains(&format!("［＃ここから{opening}］")));
        assert_eq!(
            p.xhtml.matches("class=\"page-break\"").count(),
            1,
            "{source}"
        );
        assert!(p.xhtml.contains("後</p>"));
        assert_eq!(p.block_lines.len(), p.source_map.len());
    }
}
#[test]
fn form_feed_after_scope_closing_keeps_valid_scope_and_following_page_break() {
    for (opening, closing, body) in scopes() {
        let source = format!("［＃ここから{opening}］\n{body}\n［＃ここで{closing}終わり］\u{c}後");
        let p = preview(&source);
        assert!(p.diagnostics.is_empty(), "{:?} {source}", p.diagnostics);
        assert_eq!(
            p.xhtml.matches("class=\"page-break\"").count(),
            1,
            "{source}"
        );
        assert!(p.xhtml.contains("後</p>"));
        assert!(!p.xhtml.contains(&format!("［＃ここで{closing}終わり］")));
        assert_eq!(p.block_lines.len(), p.source_map.len());
    }
}

#[test]
fn endnotes_use_endnote_semantics_and_list_items_separate_from_footnotes() {
    let source="本文［＃注参照：f］［＃注参照：e］\n［＃ここから脚注：f］\n脚注本文\n［＃ここで脚注終わり］\n［＃ここから文末注：e］\n文末注本文\n［＃ここで文末注終わり］";
    let p = preview(source);
    assert!(p.diagnostics.is_empty());
    assert!(p
        .xhtml
        .contains("id=\"note-f\" epub:type=\"footnote\" role=\"doc-footnote\""));
    assert!(p
        .xhtml
        .contains("id=\"note-e\" epub:type=\"endnote\" role=\"listitem\""));
    let end = p
        .xhtml
        .split("class=\"book-notes endnotes\"")
        .nth(1)
        .unwrap()
        .split("</section>")
        .next()
        .unwrap();
    assert!(end.contains("class=\"endnotes-list\" role=\"list\""));
    assert!(!end.contains("doc-footnote"));
    assert!(p.xhtml.contains("href=\"#note-ref-1\""));
    assert!(p.xhtml.contains("href=\"#note-ref-2\""));
    export_epub(&p.book).unwrap();
}
