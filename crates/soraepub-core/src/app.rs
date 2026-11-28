//! ローカルGUI・将来のデスクトップ版で共有する、通信/ファイル操作を持たない処理。
use crate::parser::import_aozora_with_locations;
use crate::*;
use serde::{Deserialize, Serialize};
#[cfg(test)]
use std::io::Cursor;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManuscriptInput {
    #[serde(default, skip_serializing_if = "metadata::Metadata::is_empty")]
    pub metadata: metadata::Metadata,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title_reading: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub creator_reading: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub publisher: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_path: Option<String>,
    pub title: String,
    pub source: String,
    #[serde(default)]
    pub creator: String,
    pub identifier: String,
    pub writing_mode: WritingMode,
    #[serde(default)]
    pub assets: Vec<EpubAsset>,
}

#[derive(Debug, Serialize)]
pub struct PreviewOutput {
    pub version: &'static str,
    pub xhtml: String,
    pub diagnostics: Vec<ParseDiagnostic>,
    pub book: Book,
    pub block_lines: Vec<usize>,
    /// [display UTF-16 start, end, source UTF-16 start, literal=1/atom=0], per leaf block.
    pub source_map: Vec<Vec<[usize; 4]>>,
    pub navigation: Vec<navigation::NavigationNode>,
}

fn prepare(input: &ManuscriptInput) -> (Book, Vec<ParseDiagnostic>, Vec<usize>) {
    let (mut book, diagnostics, lines) = import_aozora_with_lines(&input.title, &input.source);
    apply_metadata(&mut book, input);
    (book, diagnostics, lines)
}
fn apply_metadata(book: &mut Book, input: &ManuscriptInput) {
    book.metadata = input.metadata.clone();
    if let Some(lang) = input.metadata.languages.first() {
        book.language = lang.clone();
    }
    book.title_reading.clone_from(&input.title_reading);
    book.creator_reading.clone_from(&input.creator_reading);
    book.publisher.clone_from(&input.publisher);
    book.date.clone_from(&input.date);
    book.description.clone_from(&input.description);
    book.creator.clone_from(&input.creator);
    book.identifier.clone_from(&input.identifier);
    book.writing_mode = input.writing_mode;
}

/// 原稿を解析せず、書誌画面の未確定入力から奥付だけを確認する。
pub fn colophon_preview(input: &ManuscriptInput) -> Result<String, RenderError> {
    input.metadata.validate()?;
    let mut book = Book::default();
    apply_metadata(&mut book, input);
    book.title.clone_from(&input.title);
    Ok(colophon::document(&book)?.replace(
        "<link rel=\"stylesheet\" type=\"text/css\" href=\"../styles/book.css\" />",
        &format!("<style>{BOOK_CSS}</style>"),
    ))
}

pub fn preview(input: &ManuscriptInput) -> Result<PreviewOutput, RenderError> {
    input.metadata.validate()?;
    let (mut book, diagnostics, block_lines, locations) =
        import_aozora_with_locations(&input.title, &input.source, true);
    apply_metadata(&mut book, input);
    let mut utf16 = 0;
    let mut indices = Vec::new();
    for (byte, c) in input.source.char_indices() {
        indices.push((byte, utf16));
        utf16 += c.len_utf16();
    }
    indices.push((input.source.len(), utf16));
    let source_map = locations
        .into_iter()
        .map(|spans| {
            spans
                .into_iter()
                .map(|s| {
                    let index = indices
                        .binary_search_by_key(&s.byte_start, |p| p.0)
                        .expect("parser source boundary");
                    [s.start, s.end, indices[index].1, usize::from(s.literal)]
                })
                .collect()
        })
        .collect();
    Ok(PreviewOutput {
        version: env!("CARGO_PKG_VERSION"),
        xhtml: render_book_xhtml(&book)?,
        diagnostics,
        navigation: navigation::for_book(&book),
        book,
        block_lines,
        source_map,
    })
}

pub fn export(input: &ManuscriptInput) -> Result<Vec<u8>, RenderError> {
    let (book, _, _) = prepare(input);
    let mut assets = input.assets.clone();
    if let Some(path) = &input.cover_path {
        if !path.is_empty() && !assets.iter().any(|a| &a.path == path) {
            return Err(RenderError::MissingAsset(path.clone()));
        }
        for a in &mut assets {
            a.cover = &a.path == path;
        }
    }
    export_epub_with_assets(&book, &assets)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_contract_keeps_metadata_offsets_and_source_without_transport() {
        let json = r#"{"title":"題","creator":"著者","identifier":"urn:test:app","writing_mode":"horizontal_tb","source":"本文\r\n［＃本文終わり］\r\n入力：人［＃未知］"}"#;
        let input: ManuscriptInput = serde_json::from_str(json).unwrap();
        let original = input.source.clone();
        let result = preview(&input).unwrap();
        assert_eq!(result.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(result.book.creator, "著者");
        assert_eq!(result.book.writing_mode, WritingMode::HorizontalTb);
        assert_eq!(result.block_lines, vec![0, 1, 2]);
        assert_eq!(
            result.diagnostics[0].byte_offset,
            original.find("［＃未知］").unwrap()
        );
        assert!(result.xhtml.contains("../styles/book.css"));
        assert_eq!(input.source, original);
        let restored: ManuscriptInput =
            serde_json::from_str(&serde_json::to_string(&input).unwrap()).unwrap();
        assert_eq!(preview(&restored).unwrap().book, result.book);
    }
    #[test]
    fn export_checks_assets_in_after_text_and_does_not_need_a_server() {
        let mut input: ManuscriptInput=serde_json::from_str(r#"{"title":"","identifier":"urn:test:app","writing_mode":"vertical_rl","source":"本文\n［＃本文終わり］\n※［＃画像外字（g.png）：字］"}"#).unwrap();
        assert_eq!(
            export(&input),
            Err(RenderError::MissingAsset("g.png".into()))
        );
        input.assets.push(EpubAsset {
            path: "g.png".into(),
            media_type: "image/png".into(),
            data: vec![1],
            cover: false,
        });
        assert!(export(&input).is_ok());
    }
}

#[cfg(test)]
mod metadata_tests {
    use super::*;
    use std::io::{Cursor, Read};
    #[test]
    fn optional_metadata_is_escaped_in_opf_and_old_input_stays_readable() {
        let input:ManuscriptInput=serde_json::from_str(r#"{"title":"本","creator":"著者","identifier":"id","source":"本文","writing_mode":"vertical_rl","publisher":"A&B","date":"2026-11-18","description":"<説明>"}"#).unwrap();
        let bytes = export(&input).unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut opf = String::new();
        zip.by_name("OEBPS/package.opf")
            .unwrap()
            .read_to_string(&mut opf)
            .unwrap();
        assert!(opf.contains("<dc:publisher>A&amp;B</dc:publisher>"));
        assert!(opf.contains("<dc:date>2026-11-18</dc:date>"));
        assert!(opf.contains("<dc:description>&lt;説明&gt;</dc:description>"));
    }
}

#[cfg(test)]
mod source_location_tests {
    use super::*;
    fn input(source: &str) -> ManuscriptInput {
        serde_json::from_value(serde_json::json!({"title":"","identifier":"id","writing_mode":"vertical_rl","source":source})).unwrap()
    }
    fn texts<'a>(blocks: &'a [Block], out: &mut Vec<Option<&'a TextBlock>>) {
        for b in blocks {
            match b {
                Block::Paragraph(t) => out.push(Some(t)),
                Block::Structured(
                    StructuredBlock::Heading { content, .. } | StructuredBlock::Caption { content },
                ) => out.push(Some(content)),
                Block::Structured(
                    StructuredBlock::Indent { blocks, .. }
                    | StructuredBlock::HangingIndent { blocks, .. }
                    | StructuredBlock::ParagraphLayout { blocks, .. }
                    | StructuredBlock::LineMeasure { blocks, .. }
                    | StructuredBlock::Boxed { blocks }
                    | StructuredBlock::Horizontal { blocks }
                    | StructuredBlock::PageCentered { blocks }
                    | StructuredBlock::TextAligned { blocks, .. }
                    | StructuredBlock::GroundAligned { blocks, .. }
                    | StructuredBlock::EndAligned { blocks, .. }
                    | StructuredBlock::AfterText { blocks }
                    | StructuredBlock::CaptionGroup { blocks }
                    | StructuredBlock::Table { blocks, .. }
                    | StructuredBlock::TableRow { blocks }
                    | StructuredBlock::List { blocks, .. },
                ) => texts(blocks, out),
                _ => out.push(None),
            }
        }
    }
    fn validate(source: &str) -> PreviewOutput {
        let i = input(source);
        let p = preview(&i).unwrap();
        let original = prepare(&i);
        assert_eq!(p.book, original.0);
        assert_eq!(p.diagnostics, original.1);
        assert_eq!(p.block_lines, original.2);
        let mut leaves = Vec::new();
        for c in &p.book.chapters {
            texts(&c.blocks, &mut leaves)
        }
        assert_eq!(leaves.len(), p.source_map.len());
        assert_eq!(leaves.len(), p.block_lines.len());
        let raw: Vec<_> = source.encode_utf16().collect();
        for (block, spans) in leaves.into_iter().zip(&p.source_map) {
            let Some(block) = block else {
                assert!(spans.is_empty());
                continue;
            };
            let shown: Vec<_> = block.text.encode_utf16().collect();
            let mut end = 0;
            for &[start, stop, origin, literal] in spans {
                assert_eq!(start, end);
                assert!(stop > start && stop <= shown.len());
                assert!(origin <= raw.len());
                if literal == 1 {
                    assert_eq!(&shown[start..stop], &raw[origin..origin + stop - start]);
                }
                end = stop;
            }
            assert_eq!(end, shown.len(), "{source}");
        }
        p
    }
    #[test]
    fn source_map_uses_utf16_and_does_not_confuse_repeated_words_or_ruby_reading() {
        let source = "前😀｜猫《猫の読み》猫［＃太字］猫［＃太字終わり］後";
        let p = validate(source);
        let offset = source[..source.find("］猫").unwrap() + "］".len()]
            .encode_utf16()
            .count();
        assert!(p.source_map[0].iter().any(|s| s[2] == offset && s[3] == 1));
        validate("前\r\n［＃中見出し］［＃４字下げ］｜序《じょ》章［＃中見出し終わり］\r\n［＃本文終わり］\r\n説明");
    }
    #[test]
    fn transformed_scopes_map_to_original_annotation_and_keep_later_positions() {
        for source in [
            "前〔E'tude〕後",
            "前※［＃か半濁点、1-4-87］後",
            "前※［＃画像外字（g.png）：字］後",
            "前／″＼後",
            "前［＃左にルビ付き］青空［＃「あおぞら」のルビ付き終わり］後",
        ] {
            let p = validate(source);
            let spans = &p.source_map[0];
            let last = spans.last().unwrap();
            assert_eq!(
                last[2] + last[1] - last[0] - 1,
                source[..source.rfind('後').unwrap()].encode_utf16().count()
            );
        }
    }
    #[test]
    fn image_splits_captions_and_note_breaks_keep_maps_aligned_with_rendered_blocks() {
        for source in ["前［＃図（a.png）入る］後",include_str!("../../../tests/fixtures/warichu_user_case.txt"),"［＃キャプション］猫《ねこ》［＃太字］図［＃太字終わり］［＃キャプション終わり］\n［＃改ページ］\n次", "［＃ここから太字］\n一\n二\n［＃ここで太字終わり］\n［＃未知］"] {validate(source);}
    }
}

#[cfg(test)]
mod preview_export_parity_tests {
    use super::*;
    use std::io::Read;
    #[test]
    fn click_metadata_does_not_change_epub_xhtml_or_styles() {
        let source = format!(
            "［＃中見出し］［＃４字下げ］序［＃中見出し終わり］\n{}",
            include_str!("../../../tests/fixtures/warichu_user_case.txt")
        );
        for mode in [WritingMode::VerticalRl, WritingMode::HorizontalTb] {
            let mut input:ManuscriptInput=serde_json::from_value(serde_json::json!({"title":"","identifier":"id","writing_mode":mode,"source":source})).unwrap();
            input.writing_mode = mode;
            let preview = preview(&input).unwrap();
            let mut zip = zip::ZipArchive::new(Cursor::new(export(&input).unwrap())).unwrap();
            let mut xhtml = String::new();
            zip.by_name("OEBPS/text/chapter1.xhtml")
                .unwrap()
                .read_to_string(&mut xhtml)
                .unwrap();
            assert_eq!(preview.xhtml, xhtml);
            assert!(!xhtml.contains("data-preview-block"));
            let mut css = String::new();
            zip.by_name("OEBPS/styles/book.css")
                .unwrap()
                .read_to_string(&mut css)
                .unwrap();
            assert_eq!(css, BOOK_CSS);
        }
    }
}
