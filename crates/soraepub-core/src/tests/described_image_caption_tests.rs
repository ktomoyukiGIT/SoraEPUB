use super::*;
#[test]
fn descriptions_and_caption_quotes_become_literal_alt_text() {
    for (source, alt) in [
        (
            "［＃色分けした円と四角の図（fig01.png、横320×縦240）入る］",
            "色分けした円と四角の図",
        ),
        (
            "［＃「円と四角」のキャプション付きの図（fig02.png、横400×縦260）入る］",
            "「円と四角」のキャプション付きの図",
        ),
        ("［＃写真１（photo.JPG）入る］", "写真１"),
        ("［＃調査結果の表（table.gif）入る］", "調査結果の表"),
    ] {
        let (book, d, lines) = import_aozora_with_lines("", source);
        assert!(d.is_empty(), "{d:?}");
        assert_eq!(lines, vec![0]);
        let Block::Structured(StructuredBlock::Illustration {
            alt: actual,
            caption,
            ..
        }) = &book.chapters[0].blocks[0]
        else {
            panic!()
        };
        assert_eq!(actual, alt);
        assert!(caption.is_none());
        assert!(render_block(&book.chapters[0].blocks[0])
            .unwrap()
            .contains(&escape_html(alt)));
    }
}
#[test]
fn inline_images_keep_order_and_crlf_original_offsets() {
    let source = "前［＃色の図（a.png、横32×縦24）入る］後\r\n末［＃未知］";
    let (book, d, lines) = import_aozora_with_lines("", source);
    assert_eq!(lines, vec![0, 0, 0, 1]);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].byte_offset, source.find("［＃未知］").unwrap());
    assert!(matches!(
        book.chapters[0].blocks[1],
        Block::Structured(StructuredBlock::Illustration { .. })
    ));
}
#[test]
fn malformed_descriptions_paths_sizes_and_nested_scopes_stay_literal() {
    for source in [
        "［＃説明（a.png）入る］",
        "［＃色の図（../a.png）入る］",
        "［＃色の図（https://example.com/a.png）入る］",
        "［＃色の図（a.svg）入る］",
        "［＃色の図（a.png、横0×縦1）入る］",
        "［＃色の図（a.png、横1×縦x）入る］",
        "［＃色の図（a.png、横4294967296×縦1）入る］",
        "［＃「本文」に「図（a.png）入る］",
        "《《［＃色の図（a.png）入る］》》",
        "漢《［＃色の図（a.png）入る］》",
        "※［＃説明［＃色の図（a.png）入る］］",
        "〔A`［＃色の図（a.png）入る］〕",
        "本文［＃「［＃色の図（a.png）入る］」は未知］",
        "本文［＃未知［＃色の図（a.png）入る］］",
        "［＃キャプション］説明［＃色の図（a.png）入る］［＃キャプション終わり］",
    ] {
        let (book, _, _) = import_aozora_with_lines("", source);
        assert!(
            !book.chapters[0]
                .blocks
                .iter()
                .any(|b| matches!(b, Block::Structured(StructuredBlock::Illustration { .. }))),
            "{source}"
        );
        assert!(
            render_book_xhtml(&book)
                .unwrap()
                .contains(if source.contains("a.svg") {
                    "a.svg"
                } else {
                    "a.png"
                }),
            "{source}"
        );
    }
}
#[test]
fn whole_line_captions_preserve_ruby_decorations_and_gaiji() {
    for source in ["円と四角［＃「円と四角」はキャプション］", "円《まる》と四角［＃「円と四角」はキャプション］", "［＃キャプション］［＃太字］円《まる》※［＃画像外字（g.png）：字］［＃太字終わり］［＃キャプション終わり］"] {
        let (book,d,lines)=import_aozora_with_lines("",source);assert!(d.is_empty(),"{d:?}");assert_eq!(lines,vec![0]);
        let block=&book.chapters[0].blocks[0];assert!(matches!(block,Block::Structured(StructuredBlock::Caption{..})));
        let html=render_block(block).unwrap();assert!(html.starts_with("<p class=\"caption\">"));
        assert!(!html.contains("はキャプション"));assert!(!html.contains("キャプション終わり"));
        let json=serde_json::to_string(block).unwrap();assert_eq!(&serde_json::from_str::<Block>(&json).unwrap(),block);
    }
}
#[test]
fn caption_limits_and_body_end_remain_visible_and_diagnosed() {
    for source in [
        "円［＃「四角」はキャプション］",
        "前 円［＃「円」はキャプション］",
        "［＃キャプション］［＃キャプション終わり］",
        "［＃キャプション］円",
        "［＃ここからキャプション］\n円",
    ] {
        let (book, d, _) = import_aozora_with_lines("", source);
        assert!(!d.is_empty(), "{source}");
        assert!(render_book_xhtml(&book).unwrap().contains("［＃"));
        assert!(!book.chapters[0]
            .blocks
            .iter()
            .any(|b| matches!(b, Block::Structured(StructuredBlock::Caption { .. }))));
    }
}
#[test]
fn captions_validate_their_image_gaiji_assets_and_diagnostic_offsets() {
    let source =
        "前\r\n［＃キャプション］※［＃画像外字（g.png）：字］［＃未知］［＃キャプション終わり］";
    let (book, d, lines) = import_aozora_with_lines("", source);
    assert_eq!(lines, vec![0, 1]);
    assert_eq!(d[0].byte_offset, source.find("［＃未知］").unwrap());
    assert_eq!(
        export_epub(&book),
        Err(RenderError::MissingAsset("g.png".into()))
    );
    let asset = EpubAsset {
        path: "g.png".into(),
        media_type: "image/png".into(),
        data: vec![1],
        cover: false,
    };
    assert!(export_epub_with_assets(&book, &[asset]).is_ok());
}
