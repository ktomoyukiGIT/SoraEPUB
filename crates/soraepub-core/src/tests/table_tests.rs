use super::*;
use std::io::Read;
fn input(source: &str) -> app::ManuscriptInput {
    serde_json::from_value(serde_json::json!({"title":"表の試験","identifier":"urn:test:table","source":source,"writing_mode":"vertical_rl"})).unwrap()
}
fn preview(source: &str) -> app::PreviewOutput {
    let p = app::preview(&input(source)).unwrap();
    assert!(p.diagnostics.is_empty(), "{:?}\n{source}", p.diagnostics);
    p
}
#[test]
fn explicit_tables_are_rectangular_semantic_and_do_not_infer_normal_tabs() {
    for header in [false, true] {
        let opening = if header {
            "［＃ここから表、先頭行は見出し］"
        } else {
            "［＃ここから表］"
        };
        let source = format!("前\n{opening}\n項目\t内容\n甲\t乙\n\t\n［＃ここで表終わり］\n後");
        let p = preview(&source);
        assert_eq!(p.block_lines, [0, 2, 2, 3, 3, 4, 4, 6]);
        assert_eq!(p.source_map.len(), 8);
        let empty = source[..source.find("\n\t\n").unwrap() + 2]
            .encode_utf16()
            .count();
        assert_eq!(p.source_map[6], vec![[0, 0, empty, 1]]);
        assert_eq!(p.xhtml.matches("<table ").count(), 1);
        assert_eq!(p.xhtml.matches("<tr>").count(), 3);
        assert_eq!(
            p.xhtml.matches("<th scope=\"col\">").count(),
            if header { 2 } else { 0 }
        );
        assert_eq!(p.xhtml.matches("<td>").count(), if header { 4 } else { 6 });
        assert_eq!(
            serde_json::from_str::<Book>(&serde_json::to_string(&p.book).unwrap()).unwrap(),
            p.book
        );
    }
    let p = preview("甲\t乙\n| 甲 | 乙 |");
    assert!(!p.xhtml.contains("class=\"sora-table\""));
}
#[test]
fn table_cells_keep_crlf_emoji_ruby_decorations_links_notes_and_exact_source_offsets() {
    let source="前😀\r\n［＃参照先：d］\r\n［＃ここから表、先頭行は見出し］\r\n見出し\t内容\r\n親《おや》😀\t［＃太字］乙［＃太字終わり］［＃参照（d）：戻る］［＃注参照：n］\r\n［＃ここで表終わり］\r\n［＃ここから文末注：n］\r\n注本文\r\n［＃ここで文末注終わり］";
    let p = preview(source);
    assert_eq!(p.block_lines, [0, 1, 3, 3, 4, 4, 7]);
    let offset = source[..source.find("乙").unwrap()].encode_utf16().count();
    assert!(p.source_map[5].iter().any(|s| s[2] == offset));
    assert!(p.xhtml.contains("<ruby>親<rt>おや</rt></ruby>😀"));
    assert!(p.xhtml.contains("class=\"bold\""));
    assert!(p.xhtml.contains("class=\"cross-reference\""));
    assert!(p.xhtml.contains("class=\"note-ref\""));
    export_epub(&p.book).unwrap();
}
#[test]
fn invalid_tables_preserve_raw_rows_and_boundaries_without_extracting_images() {
    for source in ["［＃ここから表］\n甲\t乙\n丙\n［＃ここで表終わり］","［＃ここから表］\n\t\n［＃ここで表終わり］","［＃ここから表、先頭行は見出し］\n見出し\t見出し\n［＃ここで表終わり］","［＃ここから表］\n［＃ここから箇条書き］\n［＃図（missing.gif）入る］\n［＃ここで箇条書き終わり］\n［＃ここで表終わり］","［＃ここから表］\n甲\t乙","［＃ここから中見出し］\n［＃ここから表］\n甲\t乙\n［＃ここで表終わり］\n［＃ここで中見出し終わり］","［＃ここから表］\n甲\t乙\n［＃改ページ］\n後"]{
  let p=app::preview(&input(source)).unwrap();assert!(!p.diagnostics.is_empty(),"{source}");assert!(!p.xhtml.contains("class=\"sora-table\""),"{source}");assert!(p.xhtml.contains("［＃ここから表"));assert!(!p.xhtml.contains("<figure"));export_epub(&p.book).unwrap();
  if source.contains("［＃改ページ］"){assert!(p.xhtml.contains("class=\"page-break\""));assert!(p.xhtml.contains("後</p>"));}
 }
}
#[test]
fn table_cell_boundaries_do_not_leak_decorations_or_accept_multiline_content() {
    let p = app::preview(&input(
        "［＃ここから表］\n［＃太字］甲\t乙\n丙\t丁\n［＃ここで表終わり］\n後",
    ))
    .unwrap();
    assert!(!p.diagnostics.is_empty());
    assert!(p.xhtml.contains("<p>乙</p>"));
    assert!(p.xhtml.contains("<p>後</p>"));
    let p = app::preview(&input(
        "［＃ここから表］\n甲［＃改行］乙\t丙\n［＃ここで表終わり］",
    ))
    .unwrap();
    assert!(!p.diagnostics.is_empty());
    assert!(!p.xhtml.contains("<br"));
    assert!(p.xhtml.contains("甲［＃改行］乙"));
}
#[test]
fn tables_keep_empty_cells_and_link_targets_when_adjacent_to_headings_and_image_pages() {
    let source="［＃章：一］\n［＃ここから表、先頭行は見出し］\n項目\t内容\n甲\t\n\t\n［＃ここで表終わり］\n［＃参照先：fig］\n［＃図（g.gif）入る］\n［＃参照先：head］\n大見出し［＃「大見出し」は大見出し］\n［＃参照（fig）：図］・［＃参照（head）：章］\n［＃章：二］\n［＃ここから表］\n末\t尾\n［＃ここで表終わり］";
    let mut i = input(source);
    i.metadata.split_at_large_headings = true;
    let p = app::preview(&i).unwrap();
    assert!(p.diagnostics.is_empty(), "{:?}", p.diagnostics);
    let data = export_epub_with_assets(
        &p.book,
        &[EpubAsset {
            path: "g.gif".into(),
            media_type: "image/gif".into(),
            data: vec![71, 73, 70, 56, 57, 97],
            cover: false,
        }],
    )
    .unwrap();
    let mut z = zip::ZipArchive::new(Cursor::new(data)).unwrap();
    let mut table_count = 0;
    for k in 0..z.len() {
        let mut f = z.by_index(k).unwrap();
        if !f.name().ends_with(".xhtml") {
            continue;
        }
        let mut text = String::new();
        f.read_to_string(&mut text).unwrap();
        table_count += text.matches("<table ").count();
        if text.contains("項目</p>") {
            assert_eq!(text.matches("<tr>").count(), 3);
            assert_eq!(text.matches("<td>").count(), 4);
            assert!(!text.contains("<figure"));
        }
        if text.contains("id=\"xref-fig\"") {
            assert!(text.contains("<figure"));
        }
    }
    assert_eq!(table_count, 2);
}
#[test]
fn table_gaiji_assets_and_old_book_contract_are_validated() {
    let p = preview("［＃ここから表］\n記号\t※［＃画像外字（g.gif）：印］\n［＃ここで表終わり］");
    assert_eq!(
        export_epub(&p.book),
        Err(RenderError::MissingAsset("g.gif".into()))
    );
    let old:Book=serde_json::from_value(serde_json::json!({"title":"旧形式","creator":"","language":"ja","identifier":"id","writing_mode":"vertical_rl","chapters":[{"id":"c","title":"","blocks":[{"text":"本文","ranges":[]}]}]})).unwrap();
    assert!(render_book_xhtml(&old).unwrap().contains("本文</p>"));
}
#[test]
fn direct_model_tables_reject_invalid_structure_before_layout_transformations() {
    let (base, _) = import_aozora_text("", "本文");
    let paragraph = TextBlock {
        text: "本文".into(),
        ranges: vec![],
    };
    let row = |blocks| Block::from(StructuredBlock::TableRow { blocks });
    let invalid = vec![
        StructuredBlock::Table {
            header_row: false,
            blocks: vec![],
        },
        StructuredBlock::Table {
            header_row: true,
            blocks: vec![row(vec![paragraph.clone().into()])],
        },
        StructuredBlock::Table {
            header_row: false,
            blocks: vec![
                row(vec![paragraph.clone().into()]),
                row(vec![paragraph.clone().into(), paragraph.clone().into()]),
            ],
        },
        StructuredBlock::Table {
            header_row: false,
            blocks: vec![row(vec![StructuredBlock::Illustration {
                path: "g.gif".into(),
                alt: "図".into(),
                caption: None,
            }
            .into()])],
        },
        StructuredBlock::Table {
            header_row: false,
            blocks: vec![row(vec![TextBlock {
                text: "セル内\n改行".into(),
                ranges: vec![],
            }
            .into()])],
        },
        StructuredBlock::TableRow {
            blocks: vec![paragraph.into()],
        },
    ];
    for value in invalid {
        let mut b = base.clone();
        b.chapters[0].blocks = vec![value.into()];
        assert_eq!(render_book_xhtml(&b), Err(RenderError::InvalidTable));
        assert_eq!(export_epub(&b), Err(RenderError::InvalidTable));
        assert_eq!(
            render_chapter_xhtml(&b.chapters[0], WritingMode::VerticalRl),
            Err(RenderError::InvalidTable)
        );
    }
}
