//! 確認用原稿を製品と同じpreview/exportで検査し、EPUBと構造記録を書き出す。
use soraepub_core::app::{self, ManuscriptInput};
use std::{error::Error, path::PathBuf};
fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().collect();
    if args.len() != 3 {
        return Err("使い方: reader_check 入力.json 出力.epub".into());
    }
    let input: ManuscriptInput = serde_json::from_slice(&std::fs::read(&args[1])?)?;
    let output = app::preview(&input)?;
    if !output.diagnostics.is_empty() {
        return Err(format!("確認用原稿に問題があります: {:?}", output.diagnostics).into());
    }
    let dest = PathBuf::from(&args[2]);
    let bytes = app::export(&input)?;
    std::fs::write(&dest, bytes)?;
    std::fs::write(dest.with_extension("preview.xhtml"), &output.xhtml)?;
    std::fs::write(
        dest.with_extension("navigation.json"),
        serde_json::to_vec_pretty(&output.navigation)?,
    )?;
    std::fs::write(
        dest.with_extension("structure.json"),
        serde_json::to_vec_pretty(
            &serde_json::json!({"version":output.version,"identifier":input.identifier,"diagnostics":output.diagnostics,"block_lines":output.block_lines,"book":output.book}),
        )?,
    )?;
    println!("{}: 原稿診断0件・EPUB生成成功", dest.display());
    Ok(())
}
