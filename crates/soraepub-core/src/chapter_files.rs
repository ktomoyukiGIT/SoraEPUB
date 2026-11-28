//! 通常大見出しによる書き出し用分割。Bookの章/注の番号と葉の順序は変えない。
use crate::*;
#[cfg(test)]
use std::io::Cursor;
pub(crate) struct Section {
    pub title: Option<String>,
    pub blocks: Vec<Block>,
}
fn prefix(block: &Block) -> bool {
    if matches!(block, Block::Structured(StructuredBlock::Table { .. })) {
        return false;
    }
    let mut copy = block.clone();
    if let Some(children) = illustrations::children_mut(&mut copy) {
        return children.iter().all(prefix);
    }
    matches!(block,Block::Paragraph(p) if p.text.trim().is_empty()&&p.ranges.is_empty())
        || matches!(
            block,
            Block::Structured(
                StructuredBlock::SectionStart { image: None, .. }
                    | StructuredBlock::ReferenceTarget { .. }
            )
        )
}
fn has_anchor(block: &Block) -> bool {
    if matches!(block, Block::Structured(StructuredBlock::Table { .. })) {
        return false;
    }
    let mut copy = block.clone();
    if let Some(children) = illustrations::children_mut(&mut copy) {
        return children.iter().any(has_anchor);
    }
    matches!(
        block,
        Block::Structured(
            StructuredBlock::SectionStart { image: None, .. }
                | StructuredBlock::ReferenceTarget { .. }
        )
    )
}
fn trailing_prefix(blocks: &mut Vec<Block>) -> Vec<Block> {
    let mut tail = Vec::new();
    while let Some(mut block) = blocks.pop() {
        if prefix(&block) {
            tail.push(block);
            continue;
        }
        if matches!(block, Block::Structured(StructuredBlock::Table { .. })) {
            blocks.push(block);
            break;
        }
        if let Some(children) = illustrations::children_mut(&mut block) {
            let suffix = trailing_prefix(children);
            if !suffix.is_empty() {
                let mut wrapper = block.clone();
                *illustrations::children_mut(&mut wrapper).unwrap() = suffix;
                tail.push(wrapper);
            }
        }
        blocks.push(block);
        break;
    }
    tail.reverse();
    tail
}
fn push(out: &mut Vec<Section>, mut section: Section) {
    if section.title.is_some() {
        if let Some(last) = out.last_mut() {
            let mut remaining = last.blocks.clone();
            let tail = trailing_prefix(&mut remaining);
            if tail.iter().any(has_anchor) {
                last.blocks = remaining;
                let mut blocks = tail;
                blocks.extend(section.blocks);
                section.blocks = blocks;
            }
        }
        out.push(section);
    } else if let Some(last) = out.last_mut() {
        last.blocks.extend(section.blocks);
    } else {
        out.push(section);
    }
}
pub(crate) fn split(blocks: &[Block]) -> Vec<Section> {
    split_inner(blocks, &mut 0, &navigation::grouped_heading_labels(blocks))
}
fn split_inner(
    blocks: &[Block],
    index: &mut usize,
    groups: &std::collections::HashMap<usize, String>,
) -> Vec<Section> {
    let mut out = Vec::new();
    for block in blocks {
        if let Block::Structured(StructuredBlock::Heading {
            level: 2, content, ..
        }) = block
        {
            let title = groups.get(index).cloned().unwrap_or_else(|| {
                navigation::heading_text(content, 0, content.text.chars().count())
            });
            push(
                &mut out,
                Section {
                    title: if groups.get(index).is_some_and(String::is_empty) {
                        None
                    } else {
                        Some(title)
                    },
                    blocks: vec![block.clone()],
                },
            );
            *index += 1;
        } else {
            let mut copy = block.clone();
            if let Some(children) = illustrations::children_mut(&mut copy) {
                for mut section in split_inner(children, index, groups) {
                    let mut wrapper = block.clone();
                    *illustrations::children_mut(&mut wrapper).unwrap() = section.blocks;
                    section.blocks = vec![wrapper];
                    push(&mut out, section);
                }
            } else {
                *index += 1;
                push(
                    &mut out,
                    Section {
                        title: None,
                        blocks: vec![block.clone()],
                    },
                );
            }
        }
    }
    // 見えない章アンカー/空行だけの前置きを空の章ファイルにしない。元の葉は保持。
    if out.len() > 1 && out[0].title.is_none() && out[0].blocks.iter().all(prefix) {
        let mut first = out.remove(0).blocks;
        first.append(&mut out[0].blocks);
        out[0].blocks = first;
    }
    out
}
pub(crate) fn preview(blocks: &[Block]) -> Result<String, RenderError> {
    split(blocks)
        .into_iter()
        .map(|s| {
            let body = illustrations::preview(&s.blocks)?;
            Ok(if s.title.is_some() {
                format!("<div class=\"heading-chapter\">{body}</div>\n")
            } else {
                body
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeMap, io::Read};
    fn entries(book: &Book) -> BTreeMap<String, String> {
        let mut z = zip::ZipArchive::new(Cursor::new(export_epub(book).unwrap())).unwrap();
        (0..z.len())
            .filter_map(|i| {
                let mut f = z.by_index(i).unwrap();
                let name = f.name().to_string();
                if !name.ends_with("xhtml") && !name.ends_with("opf") {
                    return None;
                }
                let mut s = String::new();
                f.read_to_string(&mut s).unwrap();
                Some((name, s))
            })
            .collect()
    }
    fn book(source: &str) -> Book {
        let (mut b, d) = import_aozora_text("本", source);
        assert!(d.is_empty(), "{d:?}");
        b.metadata.split_at_large_headings = true;
        b
    }
    #[test]
    fn ordinary_large_only_and_explicit_sections_share_navigation_and_spine() {
        let b=book("［＃章：第一部］\n［＃大見出し］序《じょ》［＃大見出し終わり］\n本文\n節［＃中見出し］\n［＃ここから2字下げ］\n二章［＃大見出し］\n後半\n［＃ここで字下げ終わり］\n［＃章：第二部］\n三章［＃大見出し］\n結び");
        let e = entries(&b);
        let nav = &e["OEBPS/nav.xhtml"];
        let opf = &e["OEBPS/package.opf"];
        assert_eq!(e.keys().filter(|n| n.contains("/text/")).count(), 3);
        assert!(nav.contains("chapter1.xhtml#toc-large-1\">序</a>"), "{nav}");
        assert!(nav.contains("chapter1-part2.xhtml#toc-large-2\">二章</a>"));
        assert!(nav.contains("chapter2.xhtml#toc-large-1\">三章</a>"));
        assert!(nav.contains("#toc-middle-1\">節</a>"));
        assert!(opf.contains("<itemref idref=\"chapter1\"/><itemref idref=\"chapter1-part2\"/><itemref idref=\"chapter2\"/>"));
        assert!(e["OEBPS/text/chapter1-part2.xhtml"].contains("2em"));
        assert_eq!(
            navigation::for_book(&b)[0].children[0].children[0].title,
            "節"
        );
        let s=book("［＃同行大見出し］前［＃同行大見出し終わり］\n節［＃中見出し］\n小［＃小見出し］\n本文");
        assert_eq!(split(&s.chapters[0].blocks).len(), 1);
    }
    #[test]
    fn subsection_anchor_moves_to_heading_file_without_losing_layout_or_leaves() {
        let b=book("［＃章：部／前］\n序文\n前章［＃大見出し］\n前文\n［＃章：部／節］\n\n次章［＃大見出し］\n［＃3字下げ］本文");
        let before = b.clone();
        let x = render_book_xhtml(&b).unwrap();
        assert_eq!(b, before);
        assert_eq!(x.matches("class=\"heading-chapter\"").count(), 2);
        let e = entries(&b);
        let nav = &e["OEBPS/nav.xhtml"];
        assert!(nav.contains("chapter1-part3.xhtml#section2"), "{nav}");
        assert!(e["OEBPS/text/chapter1-part3.xhtml"].contains("3em"));
        for word in ["序文", "前文", "本文"] {
            assert_eq!(
                e.iter()
                    .filter(|(n, _)| n.contains("/text/"))
                    .map(|(_, x)| x.matches(word).count())
                    .sum::<usize>(),
                1
            )
        }
    }
    #[test]
    fn notes_cross_new_files_and_original_chapters_and_colophon_stays_last() {
        let mut b=book("［＃章：部］\n一章［＃大見出し］\n前［＃注参照：n］\n二章［＃大見出し］\n後［＃注参照：n］\n［＃章：次部］\n三章［＃大見出し］\n次［＃注参照：n］\n［＃ここから脚注：n］\n注本文\n［＃ここで脚注終わり］");
        b.metadata.colophon.enabled = true;
        let e = entries(&b);
        assert!(e["OEBPS/text/chapter1.xhtml"].contains("chapter1-part2.xhtml#note-"));
        let end = &e["OEBPS/text/chapter1-part2.xhtml"];
        assert!(end.contains("chapter1.xhtml#note-ref-"));
        assert!(!end.contains("chapter2.xhtml#note-ref-"));
        assert!(e["OEBPS/text/chapter2.xhtml"].contains("href=\"chapter2.xhtml#note-ref-3\""));
        assert!(e["OEBPS/package.opf"].contains("<itemref idref=\"generated-colophon\"/></spine>"));
    }
    #[test]
    fn disabled_default_is_omitted_and_same_render_and_file_structure() {
        let mut b = book("前\n一［＃大見出し］\n後\n二［＃大見出し］\n末");
        b.metadata.split_at_large_headings = false;
        assert!(!serde_json::to_string(&b)
            .unwrap()
            .contains("split_at_large_headings"));
        let x = render_book_xhtml(&b).unwrap();
        assert!(!x.contains("heading-chapter"));
        assert!(!x.contains("toc-large-"));
        let e = entries(&b);
        assert_eq!(e.keys().filter(|n| n.contains("/text/")).count(), 1);
        b.metadata = metadata::Metadata::default();
        assert_eq!(x, render_book_xhtml(&b).unwrap());
        b.metadata.split_at_large_headings = true;
        let decoded: Book = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        assert!(decoded.metadata.split_at_large_headings);
    }
    #[test]
    fn preview_keeps_source_maps_and_duplicate_heading_ids_avoid_explicit_ids() {
        let input:app::ManuscriptInput=serde_json::from_value(serde_json::json!({"title":"本","source":"同名［＃大見出し］\n節［＃中見出し］\n同名［＃大見出し］\n本文","identifier":"urn:test:split","writing_mode":"vertical_rl"})).unwrap();
        let before = app::preview(&input).unwrap();
        let mut enabled = input.clone();
        enabled.metadata.split_at_large_headings = true;
        let after = app::preview(&enabled).unwrap();
        assert_eq!(before.block_lines, after.block_lines);
        assert_eq!(before.source_map, after.source_map);
        assert_eq!(before.book.chapters, after.book.chapters);
        assert_eq!(after.navigation.len(), 2);
        assert_ne!(after.navigation[0].href, after.navigation[1].href);
        let mut b = after.book;
        b.chapters[0].blocks.insert(
            0,
            StructuredBlock::SectionStart {
                path: vec!["部".into()],
                anchor: "toc-large-1".into(),
                image: None,
            }
            .into(),
        );
        let nav = navigation::for_book(&b);
        assert!(nav[0].children[0]
            .href
            .as_ref()
            .unwrap()
            .ends_with("#toc-large-2"));
        assert!(render_book_xhtml(&b)
            .unwrap()
            .contains("<h2 id=\"toc-large-2\""));
    }
    #[test]
    fn title_pages_and_illustrations_remain_independent_between_headings() {
        let mut b=book("［＃章扉（a.gif）：部］\n一［＃大見出し］\n本文\n［＃挿絵（a.gif）入る］\n二［＃大見出し］\n後");
        b.metadata.colophon.enabled = true;
        let bytes = export_epub_with_assets(
            &b,
            &[EpubAsset {
                path: "a.gif".into(),
                media_type: "image/gif".into(),
                data: vec![1],
                cover: false,
            }],
        )
        .unwrap();
        let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut bodies = Vec::new();
        for i in 0..z.len() {
            let mut f = z.by_index(i).unwrap();
            if f.name().starts_with("OEBPS/text/chapter") {
                let mut s = String::new();
                f.read_to_string(&mut s).unwrap();
                bodies.push(s)
            }
        }
        assert_eq!(bodies.len(), 4);
        assert!(bodies[0].contains("image-document"));
        assert!(bodies[2].contains("image-document"));
        assert!(bodies[1].contains("toc-large-1"));
        assert!(bodies[3].contains("toc-large-2"));
    }
}
