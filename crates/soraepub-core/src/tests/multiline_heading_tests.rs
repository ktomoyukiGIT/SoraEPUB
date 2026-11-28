use super::*;
use std::collections::BTreeMap;
use std::io::Read;

fn entries(book: &Book) -> BTreeMap<String, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(export_epub(book).unwrap())).unwrap();
    (0..zip.len())
        .filter_map(|i| {
            let mut f = zip.by_index(i).unwrap();
            let name = f.name().to_string();
            if !name.ends_with("xhtml") {
                return None;
            }
            let mut text = String::new();
            f.read_to_string(&mut text).unwrap();
            Some((name, text))
        })
        .collect()
}

#[test]
fn explicit_middle_ranges_merge_only_their_own_rows_and_keep_anchor_ordinals() {
    let source = "［＃ここから2字下げ］\n［＃ここから中見出し］\n見本《みほん》の詩集\n　　（sample notes）\n［＃ここで中見出し終わり］\n［＃ここで字下げ終わり］\n見本の詩集［＃中見出し］\n副題［＃中見出し］\n［＃ここから中見出し］\n見本の詩集\n副題\n［＃ここで中見出し終わり］";
    let (book, d, lines) = import_aozora_with_lines("本", source);
    assert!(d.is_empty(), "{d:?}");
    assert_eq!(lines, [2, 3, 6, 7, 9, 10]);
    let nav = navigation::for_book(&book);
    assert_eq!(
        nav.iter().map(|n| (&*n.title, n.index)).collect::<Vec<_>>(),
        [
            ("見本の詩集 （sample notes）", 0),
            ("見本の詩集", 2),
            ("副題", 3),
            ("見本の詩集 副題", 4)
        ]
    );
    let e = entries(&book);
    let nav_html = &e["OEBPS/nav.xhtml"];
    assert!(nav_html.contains("#toc-middle-1\">見本の詩集 （sample notes）</a>"));
    assert!(!nav_html.contains("#toc-middle-2\""));
    assert!(nav_html.contains("#toc-middle-3\">見本の詩集</a>"));
    assert!(nav_html.contains("#toc-middle-5\">見本の詩集 副題</a>"));
    assert_eq!(e["OEBPS/text/chapter1.xhtml"].matches("<h3").count(), 6);
    assert!(e["OEBPS/text/chapter1.xhtml"].contains("<rt>みほん</rt>"));
}

#[test]
fn multiline_large_heading_splits_once_through_layout_and_keeps_note_links() {
    let source = "序文\n［＃ここから2字下げ］\n［＃ここから大見出し］\n第一章\n［＃3字下げ］副題\n［＃ここで大見出し終わり］\n節［＃中見出し］\n本文［＃注参照：n］\n［＃ここで字下げ終わり］\n［＃ここから大見出し］\n第二章\n続き\n［＃ここで大見出し終わり］\n後半\n［＃ここから文末注：n］\n説明\n［＃ここで文末注終わり］";
    let (mut book, d) = import_aozora_text("本", source);
    assert!(d.is_empty(), "{d:?}");
    book.metadata.split_at_large_headings = true;
    let nav = navigation::for_book(&book);
    assert_eq!(nav.len(), 2);
    assert_eq!(nav[0].title, "第一章 副題");
    assert_eq!(nav[0].children[0].title, "節");
    assert_eq!(nav[1].title, "第二章 続き");
    let e = entries(&book);
    assert_eq!(e.keys().filter(|n| n.starts_with("OEBPS/text/")).count(), 3);
    let part2 = &e["OEBPS/text/chapter1-part2.xhtml"];
    assert!(part2.contains("第一章") && part2.contains("副題"));
    assert!(part2.contains("3em"));
    assert!(e["OEBPS/nav.xhtml"].contains("chapter1-part2.xhtml#toc-large-1"));
    assert!(e["OEBPS/nav.xhtml"].contains("chapter1-part3.xhtml#toc-large-3"));
    assert!(part2.contains("chapter1-part3.xhtml#note-n"));
    assert!(e["OEBPS/text/chapter1-part3.xhtml"].contains("chapter1-part2.xhtml#note-ref-1"));
    book.metadata.split_at_large_headings = false;
    assert_eq!(
        entries(&book)
            .keys()
            .filter(|n| n.starts_with("OEBPS/text/"))
            .count(),
        1
    );
}

#[test]
fn incomplete_ranges_do_not_merge_and_explicit_boundaries_are_kept() {
    for source in [
        "［＃ここから中見出し］\n甲\n乙",
        "［＃ここから中見出し］\n甲\n乙\n［＃章：次］\n本文",
    ] {
        let (b, d) = import_aozora_text("本", source);
        assert!(!d.is_empty());
        assert!(!serde_json::to_string(&b).unwrap().contains("\"group\""));
        assert_eq!(
            navigation::for_book(&b)
                .iter()
                .take(2)
                .map(|n| n.title.as_str())
                .collect::<Vec<_>>(),
            ["甲", "乙"]
        );
    }
    let (b, d) = import_aozora_text(
        "本",
        "［＃ここから中見出し］\n甲\n［＃改ページ］\n乙\n［＃ここで中見出し終わり］",
    );
    assert!(d.is_empty());
    assert_eq!(
        navigation::for_book(&b)
            .iter()
            .map(|n| n.title.as_str())
            .collect::<Vec<_>>(),
        ["甲", "乙"]
    );
}

#[test]
fn old_book_json_remains_readable_and_explicit_groups_roundtrip() {
    let (old, _) = import_aozora_text("本", "題［＃中見出し］\n副題［＃中見出し］");
    let raw = serde_json::to_string(&old).unwrap();
    assert!(!raw.contains("\"group\""));
    assert_eq!(old, serde_json::from_str::<Book>(&raw).unwrap());
    let (book, _) = import_aozora_text(
        "本",
        "［＃ここから中見出し］\n甲\n乙\n［＃ここで中見出し終わり］",
    );
    let raw = serde_json::to_string(&book).unwrap();
    assert!(raw.contains("\"group\":0"));
    let restored: Book = serde_json::from_str(&raw).unwrap();
    assert_eq!(book, restored);
    assert_eq!(navigation::for_book(&restored)[0].title, "甲 乙");
    assert_eq!(navigation::for_book(&old).len(), 2);
}

#[test]
fn global_leaf_indices_survive_chapters_notes_blank_rows_and_non_bmp_text() {
    let source = "前書\r\n［＃章：一］\r\n［＃ここから中見出し］\r\n\r\n題《だい》😀\r\n副題\r\n［＃ここで中見出し終わり］\r\n本文［＃注参照：n］\r\n［＃章：二］\r\n［＃ここから中見出し］\r\n題\r\n副題\r\n［＃ここで中見出し終わり］\r\n［＃ここから脚注：n］\r\n注本文\r\n［＃ここで脚注終わり］";
    let input: app::ManuscriptInput = serde_json::from_value(serde_json::json!({"title":"本","source":source,"identifier":"urn:test:headings","writing_mode":"vertical_rl"})).unwrap();
    let p = app::preview(&input).unwrap();
    assert!(p.diagnostics.is_empty(), "{:?}", p.diagnostics);
    assert_eq!(p.block_lines.len(), p.source_map.len());
    let first = &p.navigation[0].children[0];
    assert_eq!(first.title, "題😀 副題");
    assert_eq!(p.block_lines[first.index], 3);
    let second = &p.navigation[1].children[0];
    assert_eq!(second.title, "題 副題");
    assert_eq!(p.block_lines[second.index], 10);
    let map = &p.source_map[first.index + 1];
    assert_eq!(
        map[0][2],
        source[..source.find("題《だい》").unwrap()]
            .encode_utf16()
            .count()
    );
}
