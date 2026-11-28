use super::*;
use std::io::Read;

fn input(source: &str) -> app::ManuscriptInput {
    serde_json::from_value(serde_json::json!({"source":source,"title":"本","identifier":"urn:test:caption","writing_mode":"vertical_rl"})).unwrap()
}
fn asset(path: &str) -> EpubAsset {
    EpubAsset {
        path: path.into(),
        media_type: "image/gif".into(),
        data: vec![1, 2],
        cover: false,
    }
}
#[test]
fn multiline_caption_keeps_rows_ruby_blank_lines_emphasis_and_source_offsets() {
    let source="前\r\n［＃図（a.gif）入る］\r\n\r\n［＃ここからキャプション］\r\n港《みなと》😀\r\n\r\n［＃太字］撮影\r\n説明［＃太字終わり］\r\n［＃ここでキャプション終わり］\r\n後";
    let p = app::preview(&input(source)).unwrap();
    assert!(p.diagnostics.is_empty(), "{:?}", p.diagnostics);
    assert_eq!(p.block_lines, [0, 1, 2, 4, 5, 6, 7, 9]);
    assert_eq!(p.source_map.len(), p.block_lines.len());
    assert_eq!(
        p.source_map[3][0][2],
        source[..source.find('港').unwrap()].encode_utf16().count()
    );
    let group = &p.book.chapters[0].blocks[3];
    let Block::Structured(StructuredBlock::CaptionGroup { blocks }) = group else {
        panic!("{group:?}")
    };
    assert_eq!(blocks.len(), 4);
    let html = render_block(group).unwrap();
    assert!(html.contains("<rt>みなと</rt>"));
    assert_eq!(html.matches("class=\"bold\"").count(), 2);
    assert!(html.contains("<p class=\"caption\"></p>"));
    assert!(!html.contains("ここからキャプション"));
    let pages = crate::illustrations::pages(&p.book.chapters[0].blocks).unwrap();
    assert_eq!(pages.len(), 3);
    assert!(pages[1].image);
    assert!(pages[1].body.contains("caption-group"));
    assert!(pages[1].body.contains("説明"));
    assert!(!pages[1].body.contains("<p>後</p>"));
}
#[test]
fn complete_caption_group_crosses_layout_wrappers_to_its_preceding_image_only() {
    for source in [
        "［＃図（a.gif）入る］\n［＃ここから4字下げ］\n［＃ここからキャプション］\n題\n説明\n［＃ここでキャプション終わり］\n［＃ここで字下げ終わり］\n後",
        "［＃ここから4字下げ］\n［＃図（a.gif）入る］\n［＃ここで字下げ終わり］\n\n［＃ここからキャプション］\n題\n説明\n［＃ここでキャプション終わり］\n後",
    ] {
        let(b,d)=import_aozora_text("",source);assert!(d.is_empty(),"{d:?}");let pages=crate::illustrations::pages(&b.chapters[0].blocks).unwrap();assert_eq!(pages.len(),2);assert!(pages[0].image&&pages[0].body.contains("caption-group"));assert!(!pages[0].body.contains("margin-inline-start:4em"));
    }
    let(b,d)=import_aozora_text("","［＃図（a.gif）入る］\n本文\n［＃ここからキャプション］\n題\n説明\n［＃ここでキャプション終わり］");
    assert!(d.is_empty());
    let pages = crate::illustrations::pages(&b.chapters[0].blocks).unwrap();
    assert!(!pages[0].body.contains("caption-group"));
    assert_eq!(pages.len(), 2);
    assert!(pages[1].body.contains("caption-group"));
}
#[test]
fn invalid_caption_ranges_keep_all_original_lines_and_do_not_extract_images() {
    for source in [
        "［＃ここからキャプション］",
        "［＃ここからキャプション］\n［＃図（inner.gif）入る］",
        "［＃ここからキャプション］\n\n［＃ここでキャプション終わり］",
        "［＃ここからキャプション］\n［＃ここからキャプション］\n題\n［＃ここでキャプション終わり］\n［＃ここでキャプション終わり］",
    ] {
        let(b,d,lines)=import_aozora_with_lines("",source);assert!(!d.is_empty());assert_eq!(d[0].byte_offset,0);assert_eq!(lines.len(),source.lines().count());let html=render_book_xhtml(&b).unwrap();assert!(html.contains("ここからキャプション"));assert!(!html.contains("caption-group\""));assert!(!html.contains("<figure"));assert!(export_epub(&b).is_ok());
    }
}
#[test]
fn structural_boundaries_end_invalid_scopes_and_nested_images_remain_literal() {
    for boundary in ["［＃章：次］", "［＃改ページ］", "［＃ここから2字下げ］"]
    {
        let source = format!(
            "［＃ここからキャプション］\n題\n{boundary}\n本文\n［＃ここでキャプション終わり］"
        );
        let (b, d) = import_aozora_text("", &source);
        assert!(!d.is_empty());
        assert!(!serde_json::to_string(&b).unwrap().contains("caption_group"));
        assert!(render_book_xhtml(&b).unwrap().contains("本文"));
    }
    let source =
        "［＃ここからキャプション］\n前［＃図（inner.gif）入る］後\n［＃ここでキャプション終わり］";
    let (b, d) = import_aozora_text("", source);
    assert!(!d.is_empty());
    let html = render_book_xhtml(&b).unwrap();
    assert!(html.contains("inner.gif"));
    assert!(!html.contains("<figure"));
    assert!(export_epub(&b).is_ok());
}
#[test]
fn caption_gaiji_notes_and_json_roundtrip_use_existing_asset_and_link_contracts() {
    let source="前\n［＃図（a.gif）入る］\n［＃ここからキャプション］\n題※［＃画像外字（g.gif）：印］\n説明［＃注参照：n］\n［＃ここでキャプション終わり］\n後\n［＃ここから文末注：n］\n注本文\n［＃ここで文末注終わり］";
    let (b, d) = import_aozora_text("", source);
    assert!(d.is_empty(), "{d:?}");
    assert_eq!(
        export_epub_with_assets(&b, &[asset("a.gif")]),
        Err(RenderError::MissingAsset("g.gif".into()))
    );
    let raw = serde_json::to_string(&b).unwrap();
    let restored: Book = serde_json::from_str(&raw).unwrap();
    assert_eq!(b, restored);
    let bytes = export_epub_with_assets(&b, &[asset("a.gif"), asset("g.gif")]).unwrap();
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut image = String::new();
    z.by_name("OEBPS/text/chapter1-part2.xhtml")
        .unwrap()
        .read_to_string(&mut image)
        .unwrap();
    assert!(image.contains("caption-group"));
    assert!(image.contains("class=\"gaiji\""));
    assert!(image.contains("chapter1-part3.xhtml#note-n"));
    let mut tail = String::new();
    z.by_name("OEBPS/text/chapter1-part3.xhtml")
        .unwrap()
        .read_to_string(&mut tail)
        .unwrap();
    assert!(tail.contains("chapter1-part2.xhtml#note-ref-1"));
}

#[test]
fn caption_markers_are_standalone_and_local_decoration_does_not_leak() {
    for source in [
        "［＃図（a.gif）入る］［＃ここからキャプション］\n説明\n［＃ここでキャプション終わり］",
        "［＃ここから中見出し］\n［＃ここからキャプション］\n説明\n［＃ここでキャプション終わり］\n［＃ここで中見出し終わり］",
    ] {
        let (b,d)=import_aozora_text("",source);assert!(!d.is_empty());assert!(!serde_json::to_string(&b).unwrap().contains("caption_group"));
    }
    let source="［＃太字］前\n［＃ここからキャプション］\n説明\n［＃ここでキャプション終わり］\n後［＃太字終わり］";
    let (b, d) = import_aozora_text("", source);
    assert!(d.is_empty(), "{d:?}");
    assert_eq!(
        render_book_xhtml(&b)
            .unwrap()
            .matches("class=\"bold\"")
            .count(),
        3
    );
    let source = "［＃ここからキャプション］\n説明\u{1}\n［＃ここでキャプション終わり］";
    let (b, d) = import_aozora_text("", source);
    assert_eq!(d[0].byte_offset, source.find('\u{1}').unwrap());
    assert!(render_book_xhtml(&b).unwrap().contains('�'));
}
