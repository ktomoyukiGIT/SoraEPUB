//! 通常図版は本文の配置コンテナから取り出し、独立した横組みページへ置く。
//! 原稿/Book/葉の順序は変えず、描画用の複製だけを分割する。
use crate::*;
#[cfg(test)]
use std::io::Cursor;

#[derive(Default)]
struct Chunk {
    image: bool,
    caption_group: bool,
    blocks: Vec<Block>,
}
pub(crate) fn children_mut(block: &mut Block) -> Option<&mut Vec<Block>> {
    match block {
        Block::Structured(
            StructuredBlock::AfterText { blocks }
            | StructuredBlock::CaptionGroup { blocks }
            | StructuredBlock::Table { blocks, .. }
            | StructuredBlock::TableRow { blocks }
            | StructuredBlock::List { blocks, .. }
            | StructuredBlock::ParagraphLayout { blocks, .. }
            | StructuredBlock::LineMeasure { blocks, .. }
            | StructuredBlock::Boxed { blocks }
            | StructuredBlock::Horizontal { blocks }
            | StructuredBlock::PageCentered { blocks }
            | StructuredBlock::TextAligned { blocks, .. }
            | StructuredBlock::GroundAligned { blocks, .. }
            | StructuredBlock::Indent { blocks, .. }
            | StructuredBlock::EndAligned { blocks, .. }
            | StructuredBlock::HangingIndent { blocks, .. },
        ) => Some(blocks),
        _ => None,
    }
}
fn is_image(block: &Block) -> bool {
    matches!(
        block,
        Block::Structured(
            StructuredBlock::Illustration { .. }
                | StructuredBlock::SectionStart { image: Some(_), .. }
        )
    )
}
fn append(out: &mut Vec<Chunk>, chunk: Chunk) {
    if !chunk.image && !chunk.caption_group {
        if let Some(last) = out
            .last_mut()
            .filter(|last| !last.image && !last.caption_group)
        {
            last.blocks.extend(chunk.blocks);
            return;
        }
    }
    out.push(chunk);
}
fn attach_caption(out: &mut Vec<Chunk>, blocks: &[Block]) -> bool {
    if out.len() > 1
        && out[out.len() - 2].image
        && !out.last().unwrap().image
        && only_spacing(&out.last().unwrap().blocks)
    {
        let spacing = out.pop().unwrap();
        out.last_mut().unwrap().blocks.extend(spacing.blocks);
    }
    if let Some(last) = out.last_mut().filter(|last| last.image) {
        last.blocks.extend_from_slice(blocks);
        true
    } else {
        false
    }
}
// 新しい参照先と直後の図を同じ出力ファイルへ置く。既存の章アンカー配置は変えない。
fn reference_prefix(blocks: &mut Vec<Block>) -> Vec<Block> {
    let mut tail = Vec::new();
    while let Some(mut b) = blocks.pop() {
        if matches!(
            &b,
            Block::Structured(StructuredBlock::ReferenceTarget { .. })
        ) || matches!(&b,Block::Paragraph(t) if t.text.trim().is_empty()&&t.ranges.is_empty())
        {
            tail.push(b);
            continue;
        }
        if matches!(b, Block::Structured(StructuredBlock::Table { .. })) {
            blocks.push(b);
            break;
        }
        if let Some(inner) = children_mut(&mut b) {
            let suffix = reference_prefix(inner);
            if !suffix.is_empty() {
                let mut wrapper = b.clone();
                *children_mut(&mut wrapper).unwrap() = suffix;
                tail.push(wrapper);
            }
        }
        blocks.push(b);
        break;
    }
    tail.reverse();
    tail
}
fn has_reference(blocks: &[Block]) -> bool {
    blocks.iter().any(|b| {
        matches!(
            b,
            Block::Structured(StructuredBlock::ReferenceTarget { .. })
        ) || children_mut(&mut b.clone()).is_some_and(|inner| has_reference(inner))
    })
}
fn split(blocks: &[Block]) -> Result<Vec<Chunk>, RenderError> {
    let mut out: Vec<Chunk> = Vec::new();
    for block in blocks {
        if let Block::Structured(StructuredBlock::Table { header_row, blocks }) = block {
            crate::render::validate_table(*header_row, blocks)?;
            append(
                &mut out,
                Chunk {
                    blocks: vec![block.clone()],
                    ..Default::default()
                },
            );
            continue;
        }
        if matches!(block, Block::Structured(StructuredBlock::TableRow { .. })) {
            return Err(RenderError::InvalidTable);
        }
        if let Block::Structured(StructuredBlock::List { blocks, .. }) = block {
            crate::render::validate_list(blocks)?;
        }
        if matches!(
            block,
            Block::Structured(
                StructuredBlock::Caption { .. } | StructuredBlock::CaptionGroup { .. }
            )
        ) {
            if attach_caption(&mut out, std::slice::from_ref(block)) {
                continue;
            }
            if matches!(
                block,
                Block::Structured(StructuredBlock::CaptionGroup { .. })
            ) {
                out.push(Chunk {
                    caption_group: true,
                    blocks: vec![block.clone()],
                    ..Default::default()
                });
                continue;
            }
        }
        if is_image(block) {
            let mut prefix = Vec::new();
            if let Some(last) = out.last_mut().filter(|c| !c.image) {
                let mut remaining = last.blocks.clone();
                let tail = reference_prefix(&mut remaining);
                if has_reference(&tail) {
                    last.blocks = remaining;
                    prefix = tail;
                }
            }
            if out.last().is_some_and(|c| c.blocks.is_empty()) {
                out.pop();
            }
            prefix.push(block.clone());
            out.push(Chunk {
                image: true,
                caption_group: false,
                blocks: prefix,
            });
            continue;
        }
        let mut container = block.clone();
        if let Some(children) = children_mut(&mut container) {
            for part in split(children)? {
                if part.image {
                    out.push(part);
                } else if part.caption_group {
                    if !attach_caption(&mut out, &part.blocks) {
                        out.push(part);
                    }
                } else {
                    let mut wrapper = block.clone();
                    *children_mut(&mut wrapper).unwrap() = part.blocks;
                    append(
                        &mut out,
                        Chunk {
                            image: false,
                            caption_group: false,
                            blocks: vec![wrapper],
                        },
                    );
                }
            }
        } else {
            append(
                &mut out,
                Chunk {
                    image: false,
                    caption_group: false,
                    blocks: vec![block.clone()],
                },
            );
        }
    }
    Ok(out)
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Leaf {
    Blank,
    Break,
    Anchor,
    Other,
}
fn leaves(blocks: &mut [Block], out: &mut Vec<Leaf>) {
    for b in blocks {
        if let Some(inner) = children_mut(b) {
            leaves(inner, out);
        } else {
            out.push(match b {
                Block::Paragraph(p) if p.text.is_empty() && p.ranges.is_empty() => Leaf::Blank,
                Block::Structured(StructuredBlock::PageBreak) => Leaf::Break,
                Block::Structured(
                    StructuredBlock::SectionStart { image: None, .. }
                    | StructuredBlock::ReferenceTarget { .. },
                ) => Leaf::Anchor,
                _ => Leaf::Other,
            });
        }
    }
}

fn only_spacing(blocks: &[Block]) -> bool {
    let mut kinds = Vec::new();
    leaves(&mut blocks.to_vec(), &mut kinds);
    !kinds.is_empty() && kinds.iter().all(|k| *k == Leaf::Blank)
}

pub(crate) struct Page {
    pub image: bool,
    pub body: String,
}
/// 装飾コンテナは本文の各断片に複製し、図版自体には引き継がない。
/// 独立頁に接する単独の改ページは重複させず、連続改ページは保持する。
pub(crate) fn pages(blocks: &[Block]) -> Result<Vec<Page>, RenderError> {
    let mut chunks = Vec::new();
    for mut chunk in split(blocks)? {
        chunk.caption_group = false;
        append(&mut chunks, chunk);
    }
    let mut out: Vec<Page> = Vec::new();
    let mut prefix = String::new();
    for i in 0..chunks.len() {
        let previous_image = i > 0 && chunks[i - 1].image;
        let next_image = chunks.get(i + 1).is_some_and(|c| c.image);
        let chunk = &mut chunks[i];
        let mut kinds = Vec::new();
        leaves(&mut chunk.blocks, &mut kinds);
        let nonblank: Vec<_> = kinds
            .iter()
            .enumerate()
            .filter(|(_, k)| !matches!(k, Leaf::Blank | Leaf::Anchor))
            .collect();
        let mut suppress = std::collections::HashSet::new();
        if !chunk.image {
            if previous_image
                && nonblank.first().is_some_and(|(_, k)| **k == Leaf::Break)
                && !nonblank.get(1).is_some_and(|(_, k)| **k == Leaf::Break)
            {
                suppress.insert(nonblank[0].0);
            }
            if next_image
                && nonblank.last().is_some_and(|(_, k)| **k == Leaf::Break)
                && !(nonblank.len() > 1 && *nonblank[nonblank.len() - 2].1 == Leaf::Break)
            {
                suppress.insert(nonblank.last().unwrap().0);
            }
        }
        // 置換対象はレンダラー自身が生成する単独PageBreakだけ。
        let mut body = chunk
            .blocks
            .iter()
            .map(|b| {
                let body = render_block(b)?;
                Ok(if chunk.image && only_spacing(std::slice::from_ref(b)) {
                    format!("<div class=\"image-boundary\">{body}</div>")
                } else {
                    body
                })
            })
            .collect::<Result<String, RenderError>>()?;
        let break_indices: Vec<_> = kinds
            .iter()
            .enumerate()
            .filter_map(|(i, k)| (*k == Leaf::Break).then_some(i))
            .collect();
        let mut ordinal = 0;
        body = body
            .split("<div class=\"page-break\"></div>\n")
            .enumerate()
            .map(|(n, piece)| {
                if n == 0 {
                    return piece.to_string();
                }
                let redundant = suppress.contains(&break_indices[ordinal]);
                ordinal += 1;
                format!(
                    "<div class=\"page-break{}\"></div>\n{piece}",
                    if redundant {
                        " redundant-page-break"
                    } else {
                        ""
                    }
                )
            })
            .collect();
        let boundary_only = !chunk.image
            && kinds
                .iter()
                .enumerate()
                .all(|(j, k)| matches!(k, Leaf::Blank | Leaf::Anchor) || suppress.contains(&j));
        if boundary_only && (previous_image || next_image) {
            let hidden = format!("<div class=\"image-boundary\">{body}</div>");
            if previous_image {
                out.last_mut().unwrap().body.push_str(&hidden);
            } else {
                prefix.push_str(&hidden);
            }
            continue;
        }
        if chunk.image {
            body = format!("{prefix}{body}");
            prefix.clear();
            out.push(Page { image: true, body });
        } else {
            out.push(Page { image: false, body });
        }
    }
    if !prefix.is_empty() {
        out.push(Page {
            image: false,
            body: prefix,
        });
    }
    Ok(out)
}
pub(crate) fn preview(blocks: &[Block]) -> Result<String, RenderError> {
    Ok(pages(blocks)?
        .into_iter()
        .map(|p| {
            if p.image {
                format!("<div class=\"illustration-page\">{}</div>\n", p.body)
            } else {
                p.body
            }
        })
        .collect())
}

/// ファイル分割前に付けた見出し/注のIDから、実ファイル内の参照先へ移す。
/// 入力は自前のレンダラーが生成するHTMLのみ（原稿中のタグはエスケープ済み）。
pub(crate) fn ids(body: &str) -> impl Iterator<Item = &str> {
    body.split(" id=\"")
        .skip(1)
        .filter_map(|s| s.split_once('"').map(|(id, _)| id))
}
pub(crate) fn rewrite_links(
    body: &str,
    locations: &std::collections::HashMap<String, String>,
    nav: bool,
) -> String {
    let mut out = String::new();
    let mut cursor = 0;
    for (at, _) in body.match_indices("href=\"") {
        let start = at + 6;
        let Some(end) = body[start..].find('"').map(|n| start + n) else {
            break;
        };
        let value = &body[start..end];
        out.push_str(&body[cursor..start]);
        if let Some((file, fragment)) = value.split_once('#') {
            let key = if nav {
                format!("{}#{fragment}", file.trim_start_matches("text/"))
            } else {
                format!("{file}#{fragment}")
            };
            if let Some(target) = locations.get(&key) {
                out.push_str(if nav { "text/" } else { "" });
                out.push_str(target);
                out.push('#');
                out.push_str(fragment);
            } else {
                out.push_str(value);
            }
        } else {
            out.push_str(value);
        }
        cursor = end;
    }
    out.push_str(&body[cursor..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    fn asset() -> EpubAsset {
        EpubAsset { path:"a.gif".into(),media_type:"image/gif".into(),data:b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff\x21\xf9\x04\x01\x00\x00\x00\x00\x2c\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02\x44\x01\x00\x3b".to_vec(),cover:false }
    }
    #[test]
    fn nested_images_escape_layout_but_text_and_source_order_remain() {
        let source="前\n［＃ここから4字下げ］\n内側\n［＃ここから地付き揃え、２０字詰め］\n［＃図（a.gif）入る：図の説明］\n説明［＃「説明」はキャプション］\n［＃ここで地付き揃え終わり］\n後の内側\n［＃ここで字下げ終わり］\n外側";
        let (book, d, lines) = import_aozora_with_lines("", source);
        assert!(d.is_empty(), "{d:?}");
        let original = serde_json::to_string(&book).unwrap();
        let p = pages(&book.chapters[0].blocks).unwrap();
        assert_eq!(p.len(), 3);
        assert!(!p[0].image && p[1].image && !p[2].image);
        assert!(
            p[0].body.contains("margin-inline-start:4em")
                && p[2].body.contains("margin-inline-start:4em")
        );
        assert!(
            !p[1].body.contains("ground-aligned") && !p[1].body.contains("margin-inline-start")
        );
        assert!(
            p[1].body.contains("figcaption>図の説明") && p[1].body.contains("class=\"caption\"")
        );
        assert_eq!(lines, [0, 2, 4, 5, 7, 9]);
        assert_eq!(serde_json::to_string(&book).unwrap(), original);
    }
    #[test]
    fn captions_after_empty_lines_stay_on_the_image_page_with_all_source_leaves() {
        let (book, d, lines) = import_aozora_with_lines(
            "",
            "［＃図（a.gif）入る］\n\n説明［＃「説明」はキャプション］\n後",
        );
        assert!(d.is_empty());
        let p = pages(&book.chapters[0].blocks).unwrap();
        assert_eq!(p.len(), 2);
        assert!(p[0].image);
        assert!(p[0].body.contains("image-boundary"));
        assert!(p[0].body.contains("class=\"caption\""));
        assert_eq!(lines, [0, 1, 2, 3]);
        assert_eq!(p[0].body.matches("<p").count(), 2);
    }
    #[test]
    fn ordinary_images_get_pages_but_image_gaiji_stays_with_text() {
        let (book, d) = import_aozora_text(
            "",
            "前※［＃画像外字（a.gif）：字］後\n［＃図（a.gif）入る］\n［＃図（a.gif）入る］\n最後",
        );
        assert!(d.is_empty(), "{d:?}");
        let p = pages(&book.chapters[0].blocks).unwrap();
        assert_eq!(
            p.iter().map(|p| p.image).collect::<Vec<_>>(),
            [false, true, true, false]
        );
        assert!(p[0].body.contains("class=\"gaiji\""));
        assert!(!p[1].body.contains("gaiji"));
    }
    #[test]
    fn boundaries_do_not_create_empty_documents_and_explicit_blank_pages_remain() {
        for source in [
            "\n［＃改ページ］\n［＃図（a.gif）入る］\n\n［＃改ページ］\n",
            "［＃図（a.gif）入る］\n\n［＃図（a.gif）入る］",
        ] {
            let (b, d) = import_aozora_text("", source);
            assert!(d.is_empty());
            let p = pages(&b.chapters[0].blocks).unwrap();
            assert!(p.iter().all(|p| p.image));
            assert_eq!(p.len(), source.matches("図（").count());
        }
        let (b, d) = import_aozora_text(
            "",
            "前\n［＃改ページ］\n［＃改ページ］\n［＃図（a.gif）入る］\n後",
        );
        assert!(d.is_empty());
        let p = pages(&b.chapters[0].blocks).unwrap();
        assert_eq!(p[0].body.matches("class=\"page-break\"").count(), 2);
        assert!(!p[0].body.contains("redundant-page-break"));
    }
    #[test]
    fn split_spine_resolves_all_heading_and_note_links_across_chapters() {
        let source="前［＃注参照：f］\n前節［＃中見出し］\n［＃図（a.gif）入る：絵］\n後節［＃中見出し］\n後［＃注参照：e］\n［＃章扉（a.gif）：第二章］\n次［＃注参照：f］\n［＃図（a.gif）入る］\n［＃ここから脚注：f］\n脚注の説明\n［＃ここで脚注終わり］\n［＃ここから文末注：e］\n文末の説明\n［＃ここで文末注終わり］";
        let (mut b, d) = import_aozora_text("本", source);
        assert!(d.is_empty(), "{d:?}");
        b.metadata.colophon.enabled = true;
        let bytes = export_epub_with_assets(&b, &[asset()]).unwrap();
        let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut docs = std::collections::HashMap::new();
        for i in 0..z.len() {
            let mut f = z.by_index(i).unwrap();
            if f.name().ends_with(".xhtml") {
                let mut text = String::new();
                f.read_to_string(&mut text).unwrap();
                docs.insert(f.name().to_string(), text);
            }
        }
        let nav = &docs["OEBPS/nav.xhtml"];
        assert!(nav.contains("chapter1-part3.xhtml#toc-middle-2"));
        assert!(nav.contains("chapter2.xhtml#section1"));
        for (file, body) in &docs {
            for value in body
                .split("href=\"")
                .skip(1)
                .filter_map(|s| s.split_once('"').map(|(v, _)| v))
            {
                if let Some((path, id)) = value.split_once('#') {
                    let target = if file == "OEBPS/nav.xhtml" {
                        format!("OEBPS/{path}")
                    } else {
                        format!("OEBPS/text/{path}")
                    };
                    let target = if path.is_empty() {
                        file.clone()
                    } else {
                        target
                    };
                    assert!(
                        docs.get(&target).is_some_and(|s| ids(s).any(|v| v == id)),
                        "{file}: {value}"
                    );
                }
            }
        }
        let image_docs: Vec<_> = docs
            .values()
            .filter(|s| s.contains("class=\"illustration-page\""))
            .collect();
        assert_eq!(image_docs.len(), 3);
        assert!(image_docs
            .iter()
            .all(|s| s.contains("body class=\"horizontal-tb image-document\"")));
        assert_eq!(
            docs.values()
                .map(|s| s.matches("id=\"note-f\"").count())
                .sum::<usize>(),
            1
        );
        assert_eq!(
            docs.values()
                .map(|s| s.matches("id=\"note-e\"").count())
                .sum::<usize>(),
            1
        );
        let mut opf = String::new();
        z.by_name("OEBPS/package.opf")
            .unwrap()
            .read_to_string(&mut opf)
            .unwrap();
        assert!(opf.contains("page-progression-direction=\"rtl\""));
        assert!(opf.contains("idref=\"generated-colophon\"/></spine>"));
    }
}
