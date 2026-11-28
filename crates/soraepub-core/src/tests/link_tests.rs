use super::*;
use std::io::Read;
fn input(source: &str) -> app::ManuscriptInput {
    serde_json::from_value(serde_json::json!({"title":"リンク試験","identifier":"urn:test:links","source":source,"writing_mode":"vertical_rl"})).unwrap()
}
#[test]
fn explicit_links_keep_raw_source_positions_and_escape_labels_and_urls() {
    let source="😀親《おや》［＃太字］［＃参照（dest）：図 & <説明>］［＃太字終わり］末\r\n［＃外部リンク（https://example.org/?a=1&b=2#xref-dest）：資料］\r\n［＃参照先：dest］\r\n本文";
    let p = app::preview(&input(source)).unwrap();
    assert!(p.diagnostics.is_empty(), "{:?}", p.diagnostics);
    assert!(
        p.xhtml.contains("href=\"#xref-dest\""),
        "{}\n{:?}",
        p.xhtml,
        p.book
    );
    assert!(p.xhtml.contains("図 &amp; &lt;説明&gt;</a>"));
    assert!(p
        .xhtml
        .contains("https://example.org/?a=1&amp;b=2#xref-dest"));
    assert_eq!(p.block_lines, [0, 1, 2, 3]);
    assert_eq!(p.source_map.len(), 4);
    assert!(p.source_map[0].iter().any(|s| s[2]
        == source[..source.find("［＃参照（").unwrap()]
            .encode_utf16()
            .count()));
    let b: Book = serde_json::from_str(&serde_json::to_string(&p.book).unwrap()).unwrap();
    assert_eq!(b, p.book);
}
#[test]
fn missing_duplicate_and_unsafe_links_keep_original_notation_with_original_offsets() {
    for source in [
        "前😀\r\n［＃参照（absent）：参照］",
        "前\n［＃参照先：d］\n［＃参照先：d］\n［＃参照（d）：参照］",
        "前\n［＃外部リンク（javascript:alert(1)）：危険］",
        "前\n［＃外部リンク（https://example.org/）：親《おや》］",
        "前\n［＃参照先：d］\n［＃ここから割り注］［＃参照（d）：参照］［＃ここで割り注終わり］",
    ] {
        let p = app::preview(&input(source)).unwrap_or_else(|e| panic!("{source}: {e}"));
        assert!(!p.diagnostics.is_empty(), "{source}");
        assert!(!p.xhtml.contains("class=\"cross-reference\""));
        assert!(!p.xhtml.contains("class=\"external-link\""));
        assert!(p
            .diagnostics
            .iter()
            .all(|d| source.is_char_boundary(d.byte_offset)
                && d.byte_offset > source.find('\n').unwrap()));
        assert!(p.xhtml.contains("［＃"));
        export_epub(&p.book).unwrap();
    }
}
#[test]
fn cross_references_follow_original_chapters_large_heading_and_image_pages() {
    let source="［＃章：一］\n［＃参照（h）：見出し］・［＃参照（fig）：図］・［＃参照（end）：末尾］［＃注参照：n］\n［＃参照先：h］\n見出し［＃「見出し」は大見出し］\n本文\n［＃参照先：fig］\n［＃挿絵（g.gif）入る］\n［＃章：二］\n［＃参照先：end］\n戻る［＃参照（h）：戻る］\n［＃ここから文末注：n］\n注本文\n［＃ここで文末注終わり］";
    let mut i = input(source);
    i.metadata.split_at_large_headings = true;
    let p = app::preview(&i).unwrap();
    assert!(p.diagnostics.is_empty(), "{:?}", p.diagnostics);
    let gif = EpubAsset {
        path: "g.gif".into(),
        media_type: "image/gif".into(),
        data: vec![71, 73, 70, 56, 57, 97],
        cover: false,
    };
    let data = export_epub_with_assets(&p.book, &[gif]).unwrap();
    let mut z = zip::ZipArchive::new(Cursor::new(data)).unwrap();
    let mut files = std::collections::HashMap::new();
    for k in 0..z.len() {
        let mut f = z.by_index(k).unwrap();
        if f.name().starts_with("OEBPS/text/") {
            let name = f.name().trim_start_matches("OEBPS/text/").to_string();
            let mut text = String::new();
            f.read_to_string(&mut text).unwrap();
            files.insert(name, text);
        }
    }
    for id in ["h", "fig", "end"] {
        let (file, _) = files
            .iter()
            .find(|(_, s)| s.contains(&format!("id=\"xref-{id}\"")))
            .unwrap();
        assert!(
            files
                .values()
                .any(|s| s.contains(&format!("href=\"{file}#xref-{id}\""))),
            "{id} => {file}"
        );
    }
    assert!(files
        .iter()
        .find(|(_, s)| s.contains("id=\"xref-fig\""))
        .unwrap()
        .1
        .contains("<figure"));
    assert!(files
        .iter()
        .find(|(_, s)| s.contains("id=\"xref-h\""))
        .unwrap()
        .1
        .contains("見出し</h2>"));
    let first = files.get("chapter1.xhtml").unwrap();
    assert!(first.contains("chapter2.xhtml#note-n"));
}
#[test]
fn urls_are_explicit_http_only_and_never_fetched() {
    for u in [
        "https://example.org",
        "http://localhost:4318/a?q=1&b=2#x",
        "https://[::1]:8080/%E6%9C%AC",
        "https://example.org/a(b)'c",
    ] {
        assert!(links::valid_external_url(u), "{u}");
    }
    for u in [
        "javascript:x",
        "data:text/html,x",
        "file:///tmp/a",
        "mailto:a@example.org",
        "https://",
        "https:///path",
        "https://a@b/",
        "https://x\\y/",
        "https://a b/",
        "https://a/%xx",
        "https://日本語/",
        "https://-bad/",
        "https://bad./",
        "https://x:0/",
        "https://x:65536/",
        "https://x:/",
        "https://example.org/a[b]",
        "https://example.org/a#b#c",
        "https://[broken]/",
        "https://x/\n",
    ] {
        assert!(!links::valid_external_url(u), "{u}");
    }
}
#[test]
fn direct_book_json_rejects_forged_links_and_duplicate_targets() {
    let (mut b, d) = import_aozora_text("", "［＃参照先：d］\n［＃参照（d）：本文］");
    assert!(d.is_empty());
    let duplicate = b.chapters[0].blocks[0].clone();
    b.chapters[0].blocks.push(duplicate);
    assert!(export_epub(&b).is_err());
    b.chapters[0].blocks.pop();
    let mut text = if let Block::Paragraph(t) = &b.chapters[0].blocks[1] {
        t.clone()
    } else {
        panic!("リンク段落")
    };
    if let DecorationKind::Link { chapter, .. } = &mut text.ranges[0].kind {
        *chapter = Some(usize::MAX)
    }
    assert!(render_text_block(&text).is_err());
    notes::each_text_mut(&mut b.chapters[0].blocks, &mut |t| {
        for r in &mut t.ranges {
            if let DecorationKind::Link { target, .. } = &mut r.kind {
                *target = "javascript:x".into()
            }
        }
    });
    assert!(render_book_xhtml(&b).is_err());
    assert!(export_epub(&b).is_err());
}
#[test]
fn links_in_headings_lists_and_captions_have_plain_navigation_labels() {
    let s="［＃参照先：d］\n［＃ここから中見出し］\n［＃外部リンク（https://example.org/）：資料］\n［＃ここで中見出し終わり］\n［＃ここから箇条書き］\n［＃参照（d）：戻る］\n［＃ここで箇条書き終わり］\n［＃キャプション］［＃参照（d）：説明］［＃キャプション終わり］";
    let (b, d) = import_aozora_text("", s);
    assert!(d.is_empty(), "{d:?}");
    assert!(render_book_xhtml(&b).unwrap().contains("cross-reference"));
    assert_eq!(navigation::for_book(&b)[0].title, "資料");
}
