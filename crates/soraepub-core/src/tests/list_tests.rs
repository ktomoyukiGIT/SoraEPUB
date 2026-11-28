use super::*;
use std::io::Read;

fn input(source: &str) -> app::ManuscriptInput {
    serde_json::from_value(serde_json::json!({"title":"リスト試験","source":source,"identifier":"urn:test:list","writing_mode":"vertical_rl"})).unwrap()
}
fn list(source: &str) -> Book {
    let (b, d) = import_aozora_text("", source);
    assert!(d.is_empty(), "{d:?}");
    b
}
#[test]
fn explicit_lists_are_semantic_and_blank_rows_do_not_advance_numbers() {
    for (name, tag) in [("箇条書き", "ul"), ("番号付きリスト", "ol")] {
        let source =
            format!("前\n［＃ここから{name}］\n一つ目\n\n二つ目\n［＃ここで{name}終わり］\n後");
        let p = app::preview(&input(&source)).unwrap();
        assert!(p.diagnostics.is_empty());
        assert_eq!(p.block_lines, [0, 2, 3, 4, 6]);
        assert_eq!(p.source_map.len(), 5);
        assert!(p.xhtml.contains(&format!("<{tag} class=\"sora-list\"")));
        assert_eq!(
            p.xhtml.matches("<li>").count() + p.xhtml.matches("<li ").count(),
            3
        );
        assert_eq!(p.xhtml.matches("class=\"list-gap\"").count(), 1);
        if tag == "ol" {
            assert!(p.xhtml.contains("<li value=\"1\"><span class=\"list-marker\" aria-hidden=\"true\"><span class=\"auto-number auto-number-tcy\">1</span><span class=\"list-marker-period\">．</span></span><p>一つ目"));
            assert!(p.xhtml.contains("<li value=\"1\" class=\"list-gap\""));
            assert!(p.xhtml.contains("<li value=\"2\"><span class=\"list-marker\" aria-hidden=\"true\"><span class=\"auto-number auto-number-tcy\">2</span><span class=\"list-marker-period\">．</span></span><p>二つ目"));
        }
        assert_eq!(
            serde_json::from_str::<Book>(&serde_json::to_string(&p.book).unwrap()).unwrap(),
            p.book
        );
    }
    let b = list("・一つ目\n1. 二つ目\n（一）三つ目");
    assert!(!render_book_xhtml(&b).unwrap().contains("sora-list\""));
}
#[test]
fn list_items_keep_ruby_decorations_emoji_and_original_utf16_positions() {
    let source="前\r\n［＃ここから箇条書き］\r\n親《おや》😀\r\n［＃太字］二つ目［＃太字終わり］\r\n［＃ここで箇条書き終わり］\r\n後";
    let p = app::preview(&input(source)).unwrap();
    assert!(p.diagnostics.is_empty());
    assert_eq!(p.block_lines, [0, 2, 3, 5]);
    assert_eq!(
        p.source_map[1][0][2],
        source[..source.find('親').unwrap()].encode_utf16().count()
    );
    assert!(p.xhtml.contains("<rt>おや</rt>"));
    assert!(p.xhtml.contains("class=\"bold\""));
    let b=list("［＃ここから番号付きリスト］\n\n甲\n［＃太字］　［＃太字終わり］\n乙\n［＃ここで番号付きリスト終わり］");
    let h = render_book_xhtml(&b).unwrap();
    assert!(h.contains("<li value=\"0\" class=\"list-gap\""));
    assert!(h.contains("<li value=\"2\"><span class=\"list-marker\" aria-hidden=\"true\"><span class=\"auto-number auto-number-tcy\">2</span><span class=\"list-marker-period\">．</span></span><p>乙"));
}
#[test]
fn invalid_empty_nested_mismatched_and_heading_scopes_keep_raw_manuscript() {
    for source in [
        "［＃ここから箇条書き］",
        "［＃ここから箇条書き］\n\n［＃ここで箇条書き終わり］",
        "［＃ここから箇条書き］\n［＃太字］［＃太字終わり］\n［＃ここで箇条書き終わり］",
        "［＃ここから箇条書き］\n甲\n［＃ここで番号付きリスト終わり］",
        "［＃ここから箇条書き］\n［＃ここから番号付きリスト］\n甲\n［＃ここで番号付きリスト終わり］\n［＃ここで箇条書き終わり］",
        "［＃ここから中見出し］\n［＃ここから箇条書き］\n甲\n［＃ここで箇条書き終わり］\n［＃ここで中見出し終わり］",
    ] { let (b,d)=import_aozora_text("",source);assert!(!d.is_empty(),"{source}");let html=render_book_xhtml(&b).unwrap();assert!(html.contains("ここから箇条書き"));assert!(!html.contains("sora-list\"")); }
    for boundary in ["［＃章：次］", "［＃改ページ］", "［＃ここから2字下げ］"]
    {
        let source =
            format!("［＃ここから箇条書き］\n甲\n{boundary}\n後\n［＃ここで箇条書き終わり］");
        let (b, d) = import_aozora_text("", &source);
        assert!(!d.is_empty());
        assert!(!render_book_xhtml(&b).unwrap().contains("sora-list\""));
    }
}
#[test]
fn images_inside_items_are_not_extracted_and_caption_nesting_is_rejected() {
    let source =
        "［＃ここから箇条書き］\n前［＃図（inner.png）入る］後\n［＃ここで箇条書き終わり］";
    let (b, d) = import_aozora_text("", source);
    assert!(!d.is_empty());
    let h = render_book_xhtml(&b).unwrap();
    assert!(h.contains("inner.png"));
    assert!(!h.contains("<figure"));
    assert!(export_epub(&b).is_ok());
    let(b,d)=import_aozora_text("","［＃ここからキャプション］\n［＃ここから箇条書き］\n甲\n［＃ここで箇条書き終わり］\n［＃ここでキャプション終わり］");
    assert!(!d.is_empty());
    let h = render_book_xhtml(&b).unwrap();
    assert!(!h.contains("sora-list\""));
    assert!(h.contains("ここからキャプション"));
}
#[test]
fn gaiji_assets_note_backlinks_and_heading_indices_survive_list_containers() {
    let source="［＃章：一］\n［＃ここから番号付きリスト］\n項目※［＃画像外字（g.gif）：印］［＃注参照：n］\n二項目\n［＃ここで番号付きリスト終わり］\n節［＃中見出し］\n［＃章：二］\n後\n［＃ここから文末注：n］\n注本文\n［＃ここで文末注終わり］";
    let b = list(source);
    assert_eq!(
        export_epub(&b),
        Err(RenderError::MissingAsset("g.gif".into()))
    );
    let p = app::preview(&input(source)).unwrap();
    let n = &p.navigation[0].children[0];
    assert_eq!(n.title, "節");
    assert_eq!(p.block_lines[n.index], 5);
    let bytes = export_epub_with_assets(
        &b,
        &[EpubAsset {
            path: "g.gif".into(),
            media_type: "image/gif".into(),
            data: vec![1, 2],
            cover: false,
        }],
    )
    .unwrap();
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut first = String::new();
    z.by_name("OEBPS/text/chapter1.xhtml")
        .unwrap()
        .read_to_string(&mut first)
        .unwrap();
    assert!(first.contains("class=\"sora-list\""));
    assert!(first.contains("href=\"chapter2.xhtml#note-n\""));
    let mut last = String::new();
    z.by_name("OEBPS/text/chapter2.xhtml")
        .unwrap()
        .read_to_string(&mut last)
        .unwrap();
    assert!(last.contains("href=\"chapter1.xhtml#note-ref-1\""));
}
#[test]
fn direct_book_list_validation_rejects_nested_or_empty_structures() {
    for blocks in [
        vec![],
        vec![TextBlock {
            text: "　".into(),
            ranges: vec![],
        }
        .into()],
        vec![StructuredBlock::PageBreak.into()],
    ] {
        assert_eq!(
            render_block(
                &StructuredBlock::List {
                    ordered: true,
                    blocks
                }
                .into()
            ),
            Err(RenderError::InvalidList)
        );
    }
    let book = Book {
        chapters: vec![Chapter {
            id: "c".into(),
            title: "本".into(),
            blocks: vec![StructuredBlock::List {
                ordered: false,
                blocks: vec![StructuredBlock::Illustration {
                    path: "g.gif".into(),
                    alt: "図".into(),
                    caption: None,
                }
                .into()],
            }
            .into()],
        }],
        ..Book::default()
    };
    assert_eq!(render_book_xhtml(&book), Err(RenderError::InvalidList));
    assert_eq!(
        export_epub_with_assets(
            &book,
            &[EpubAsset {
                path: "g.gif".into(),
                media_type: "image/gif".into(),
                data: vec![1, 2],
                cover: false
            }]
        ),
        Err(RenderError::InvalidList)
    );
    let old = r#"{"text":"旧本文","ranges":[]}"#;
    assert!(serde_json::from_str::<Block>(old).is_ok());
}
