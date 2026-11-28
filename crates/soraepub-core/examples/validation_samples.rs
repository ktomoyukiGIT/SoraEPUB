//! EPUBCheck用の代表出力を生成する。出力先フォルダを引数で指定する。
use soraepub_core::*;
use std::{error::Error, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let out = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("出力先フォルダが必要です")?,
    );
    std::fs::create_dir_all(&out)?;
    // 1x1 GIF: 外部画像ファイルに依存しない実画像。
    let image = EpubAsset {
        path: "art.gif".into(), media_type: "image/gif".into(), cover: false,
        data: b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff\x21\xf9\x04\x01\x00\x00\x00\x00\x2c\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02\x44\x01\x00\x3b".to_vec(),
    };
    let source = concat!(
        include_str!("../../../tests/fixtures/ocr_markup.txt"),
        include_str!("../../../tests/fixtures/separators_alignment.txt"),
        include_str!("../../../tests/fixtures/continuous_indent.txt"),
        include_str!("../../../tests/fixtures/inline_headings.txt"),
        include_str!("../../../tests/fixtures/unicode_gaiji.txt"),
        include_str!("../../../tests/fixtures/jis_gaiji.txt"),
        include_str!("../../../tests/fixtures/paired_ruby.txt"),
        include_str!("../../../tests/fixtures/accents.txt"),
        include_str!("../../../tests/fixtures/image_gaiji.txt"),
        include_str!("../../../tests/fixtures/kunten.txt"),
        include_str!("../../../tests/fixtures/editorial_iteration.txt"),
        include_str!("../../../tests/fixtures/inline_end.txt"),
        "［＃ここから2字下げ］\n連結前。\n［＃ここから3字下げ、折り返して4字下げ、地から1字上げ］\n連結後。\n［＃ここで字下げ終わり］\n",
        "\n［＃太字］強調［＃太字終わり］と［＃斜体］italic［＃斜体終わり］\n",
        "［＃説明の図（art.gif、横1×縦1）入る］\n説明［＃「説明」はキャプション］\n［＃キャプション］図《ず》と［＃太字］説明［＃太字終わり］［＃キャプション終わり］\n",
        "猫《ねこ》［＃「猫」は中見出し］\n",
        "［＃ページの左右中央］\n［＃３字下げ］中央の扉［＃中見出し］\n［＃改ページ］\n",
        "［＃章扉（art.gif）：第二章］\n",
        "［＃図（art.gif）入る：説明／二行目］\n",
        "青空《あおぞら》［＃「青空」の左に「sky」のルビ］\n",
        "本文［＃割り注］前半［＃改行］後半［＃割り注終わり］。\n",
        "［＃ここから罫囲み］\n［＃ここから横組み］\nA+B=123\n［＃ここで横組み終わり］\n［＃ここで罫囲み終わり］\n",
        include_str!("../../../tests/fixtures/body_end.txt"),
        "［＃章：目次確認］\n同名［＃「同名」は中見出し］\n同名［＃「同名」は中見出し］\n［＃同行中見出し］山《やま》川《かわ》［＃同行中見出し終わり］\n",
        "［＃白丸傍点］強調［＃白丸傍点終わり］\n［＃改ページ］\n終わり。"
    );
    for (name, mode) in [
        ("vertical", WritingMode::VerticalRl),
        ("horizontal", WritingMode::HorizontalTb),
    ] {
        let (mut book, diagnostics) = import_aozora_text("検証用書籍", source);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        book.writing_mode = mode;
        std::fs::write(
            out.join(format!("{name}.epub")),
            export_epub_with_assets(&book, std::slice::from_ref(&image))?,
        )?;
    }
    let (mut book, diagnostics) = import_aozora_text("", "本文のみ。山《やま》川《かわ》。");
    assert!(diagnostics.is_empty());
    book.identifier.clear();
    std::fs::write(out.join("empty-metadata.epub"), export_epub(&book)?)?;
    Ok(())
}
