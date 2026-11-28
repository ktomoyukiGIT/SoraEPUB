//! 明示章/節と中見出しから、EPUB・GUI共通の目次を生成する。
use crate::render::{complex_inline_headings, inline_heading_level, is_inline_heading};
use crate::*;
use serde::Serialize;
#[cfg(test)]
use std::io::Cursor;

#[derive(Debug, Default, Serialize)]
pub struct NavigationNode {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generated: Option<String>,
    pub title: String,
    pub index: usize,
    pub children: Vec<NavigationNode>,
    #[serde(skip)]
    pub(crate) href: Option<String>,
    #[serde(skip)]
    section: bool,
    #[serde(skip)]
    explicit: bool,
}

fn children(block: &Block) -> Option<&[Block]> {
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

fn section<'a>(
    nodes: &'a mut Vec<NavigationNode>,
    path: &[String],
    href: &str,
    index: usize,
) -> &'a mut Vec<NavigationNode> {
    let Some((title, rest)) = path.split_first() else {
        return nodes;
    };
    let at = nodes
        .iter()
        .position(|n| n.section && n.title == *title)
        .unwrap_or_else(|| {
            nodes.push(NavigationNode {
                title: title.clone(),
                index,
                section: true,
                ..Default::default()
            });
            nodes.len() - 1
        });
    let node = &mut nodes[at];
    if node.href.is_none() || (rest.is_empty() && !node.explicit) {
        node.href = Some(href.into());
        node.index = index;
    }
    if rest.is_empty() {
        node.explicit = true;
        return &mut node.children;
    }
    section(&mut node.children, rest, href, index)
}

pub(crate) fn heading_text(content: &TextBlock, start: usize, end: usize) -> String {
    let chars: Vec<_> = content.text.chars().collect();
    let mut label = String::new();
    let mut i = start;
    while i < end.min(chars.len()) {
        if let Some(r) = content.ranges.iter().find(|r| {
            r.start <= i
                && i < r.end
                && matches!(
                    r.kind,
                    DecorationKind::NoteReference { .. }
                        | DecorationKind::Link {
                            chapter: Some(_),
                            ..
                        }
                )
        }) {
            if let DecorationKind::Link { label: display, .. } = &r.kind {
                if i == r.start {
                    label.push_str(display)
                }
            }
            i = r.end;
        } else {
            label.push(chars[i]);
            i += 1;
        }
    }
    label.trim().to_string()
}

/// 同じ明示範囲の連続した見出し行だけを結合する。通常見出し/ページ境界は越えない。
/// キーは既存の葉ブロック順。続行にも空ラベルを置き、アンカーの採番は維持する。
pub(crate) fn grouped_heading_labels(blocks: &[Block]) -> std::collections::HashMap<usize, String> {
    fn collect<'a>(blocks: &'a [Block], out: &mut Vec<&'a Block>) {
        for block in blocks {
            if let Some(inner) = children(block) {
                collect(inner, out);
            } else {
                out.push(block);
            }
        }
    }
    let mut leaves = Vec::new();
    collect(blocks, &mut leaves);
    let mut labels = std::collections::HashMap::new();
    let mut i = 0;
    while i < leaves.len() {
        let Block::Structured(StructuredBlock::Heading {
            level,
            group: Some(id),
            ..
        }) = leaves[i]
        else {
            i += 1;
            continue;
        };
        let start = i;
        let mut parts = Vec::new();
        while let Some(Block::Structured(StructuredBlock::Heading {
            level: next,
            group: Some(group),
            content,
        })) = leaves.get(i).copied()
        {
            if next != level || group != id {
                break;
            }
            let text = heading_text(content, 0, content.text.chars().count());
            if !text.is_empty() {
                parts.push(text);
            }
            i += 1;
        }
        labels.insert(start, parts.join(" "));
        for continuation in start + 1..i {
            labels.insert(continuation, String::new());
        }
    }
    labels
}
fn middle_labels(block: &Block) -> Vec<String> {
    let (content, ordinary) = match block {
        Block::Paragraph(content) | Block::Structured(StructuredBlock::Caption { content }) => {
            (content, false)
        }
        Block::Structured(StructuredBlock::Heading { level, content, .. }) => {
            (content, *level == 3)
        }
        _ => return vec![],
    };
    let mut labels = Vec::new();
    if ordinary {
        labels.push(heading_text(content, 0, content.text.chars().count()));
    }
    if !complex_inline_headings(&content.ranges) {
        let mut headings: Vec<_> = content
            .ranges
            .iter()
            .filter(|r| {
                is_inline_heading(&r.kind) && r.start < r.end && inline_heading_level(r) == "3"
            })
            .collect();
        headings.sort_by_key(|r| (r.start, r.end));
        let chars: Vec<_> = content.text.chars().collect();
        for h in headings {
            if chars.get(h.start..h.end).is_some() {
                labels.push(heading_text(content, h.start, h.end));
            }
        }
    }
    labels
}

fn reserved_anchors(blocks: &[Block], names: &mut std::collections::HashSet<String>) {
    for block in blocks {
        if let Some(inner) = children(block) {
            reserved_anchors(inner, names);
        }
        if let Block::Structured(StructuredBlock::SectionStart { anchor, .. }) = block {
            names.insert(anchor.clone());
        }
    }
}

pub(crate) fn chapter_nodes(
    blocks: &[Block],
    href: &str,
    index: &mut usize,
) -> Vec<NavigationNode> {
    chapter_nodes_with_large(blocks, href, index, false)
}
pub(crate) fn chapter_nodes_with_large(
    blocks: &[Block],
    href: &str,
    index: &mut usize,
    include_large: bool,
) -> Vec<NavigationNode> {
    struct HeadingState {
        middle: usize,
        large: usize,
        active: Option<usize>,
        enabled: bool,
        groups: std::collections::HashMap<usize, String>,
    }
    fn visit(
        blocks: &[Block],
        href: &str,
        index: &mut usize,
        headings: &mut HeadingState,
        path: &mut Vec<String>,
        nodes: &mut Vec<NavigationNode>,
        reserved: &std::collections::HashSet<String>,
    ) {
        for block in blocks {
            if let Some(inner) = children(block) {
                visit(inner, href, index, headings, path, nodes, reserved);
                continue;
            }
            if let Block::Structured(StructuredBlock::SectionStart {
                path: next, anchor, ..
            }) = block
            {
                section(nodes, next, &format!("{href}#{anchor}"), *index);
                path.clone_from(next);
                headings.active = None;
            }
            if headings.enabled {
                if let Block::Structured(StructuredBlock::Heading {
                    level: 2, content, ..
                }) = block
                {
                    if !headings.groups.get(index).is_some_and(String::is_empty) {
                        headings.active = None;
                    }
                    headings.large += 1;
                    while reserved.contains(&format!("toc-large-{}", headings.large)) {
                        headings.large += 1;
                    }
                    let title =
                        headings.groups.get(index).cloned().unwrap_or_else(|| {
                            heading_text(content, 0, content.text.chars().count())
                        });
                    if !title.is_empty() {
                        let mut siblings = &mut *nodes;
                        for part in path.iter() {
                            let at = siblings
                                .iter()
                                .position(|n| n.section && n.title == *part)
                                .unwrap();
                            siblings = &mut siblings[at].children;
                        }
                        headings.active = Some(siblings.len());
                        siblings.push(NavigationNode {
                            title,
                            index: *index,
                            href: Some(format!("{href}#toc-large-{}", headings.large)),
                            ..Default::default()
                        });
                    }
                }
            }
            let mut labels = middle_labels(block);
            if matches!(
                block,
                Block::Structured(StructuredBlock::Heading { level: 3, .. })
            ) {
                if let Some(title) = headings.groups.get(index) {
                    labels[0].clone_from(title);
                }
            }
            for title in labels {
                headings.middle += 1;
                while reserved.contains(&format!("toc-middle-{}", headings.middle)) {
                    headings.middle += 1;
                }
                if title.is_empty() {
                    continue;
                }
                // The current explicit section already exists; never merge a heading by its title.
                let mut siblings = &mut *nodes;
                for part in path.iter() {
                    let at = siblings
                        .iter()
                        .position(|n| n.section && n.title == *part)
                        .unwrap();
                    siblings = &mut siblings[at].children;
                }
                if headings.enabled {
                    if let Some(at) = headings.active {
                        siblings = &mut siblings[at].children;
                    }
                }
                siblings.push(NavigationNode {
                    title,
                    index: *index,
                    href: Some(format!("{href}#toc-middle-{}", headings.middle)),
                    ..Default::default()
                });
            }
            *index += 1;
        }
    }
    let mut nodes = Vec::new();
    let mut reserved = std::collections::HashSet::new();
    reserved_anchors(blocks, &mut reserved);
    let groups = grouped_heading_labels(blocks)
        .into_iter()
        .map(|(i, title)| (i + *index, title))
        .collect();
    visit(
        blocks,
        href,
        index,
        &mut HeadingState {
            middle: 0,
            large: 0,
            active: None,
            enabled: include_large,
            groups,
        },
        &mut Vec::new(),
        &mut nodes,
        &reserved,
    );
    nodes
}

pub fn for_book(book: &Book) -> Vec<NavigationNode> {
    let mut nodes = Vec::new();
    let mut index = 0;
    for (i, chapter) in book.chapters.iter().enumerate() {
        nodes.extend(chapter_nodes_with_large(
            &chapter.blocks,
            &format!("text/chapter{}.xhtml", i + 1),
            &mut index,
            book.metadata.split_at_large_headings,
        ));
        for note in book.notes.iter().filter(|n| n.chapter == i) {
            let _ = chapter_nodes(&note.blocks, "", &mut index);
        }
    }
    if book.metadata.colophon.enabled && book.metadata.colophon.toc {
        nodes.push(NavigationNode {
            title: book.metadata.colophon.heading.trim().into(),
            index,
            generated: Some("colophon".into()),
            href: Some("text/colophon.xhtml".into()),
            ..Default::default()
        });
    }
    nodes
}

// Match only markup generated by our renderer; manuscript '<' is already escaped.
// Ordinary h3 and accepted inline level-3 headings occur in the same order as middle_labels.
pub(crate) fn anchor_html(body: &str) -> String {
    let mut points = Vec::new();
    for (prefix, len) in [
        ("<h3", 3),
        ("<span class=\"run-in-heading inline-heading-level-3\"", 5),
        ("<span class=\"window-heading inline-heading-level-3\"", 5),
    ] {
        points.extend(body.match_indices(prefix).map(|(at, _)| at + len));
    }
    points.sort_unstable();
    let mut result = String::new();
    let mut start = 0;
    let mut ordinal = 0;
    for at in points {
        ordinal += 1;
        while body.contains(&format!("id=\"toc-middle-{ordinal}\"")) {
            ordinal += 1;
        }
        result.push_str(&body[start..at]);
        result.push_str(&format!(" id=\"toc-middle-{ordinal}\""));
        start = at;
    }
    result.push_str(&body[start..]);
    result
}

// 大見出しの採番は既存中見出しのIDを変更しない。
pub(crate) fn anchor_html_with_large(body: &str) -> String {
    let body = anchor_html(body);
    let mut out = String::new();
    let mut start = 0;
    let mut ordinal = 0;
    for (at, _) in body.match_indices("<h2") {
        ordinal += 1;
        while body.contains(&format!("id=\"toc-large-{ordinal}\"")) {
            ordinal += 1;
        }
        out.push_str(&body[start..at + 3]);
        out.push_str(&format!(" id=\"toc-large-{ordinal}\""));
        start = at + 3;
    }
    out.push_str(&body[start..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generated_heading_ids_avoid_explicit_section_anchor_collisions() {
        let book = Book {
            chapters: vec![Chapter {
                id: "c".into(),
                title: "".into(),
                blocks: vec![
                    StructuredBlock::SectionStart {
                        path: vec!["章".into()],
                        anchor: "toc-middle-1".into(),
                        image: None,
                    }
                    .into(),
                    StructuredBlock::Heading {
                        level: 3,
                        group: None,
                        content: TextBlock {
                            text: "節".into(),
                            ranges: vec![],
                        },
                    }
                    .into(),
                ],
            }],
            ..Book::default()
        };
        let nodes = for_book(&book);
        assert!(nodes[0].children[0]
            .href
            .as_ref()
            .unwrap()
            .ends_with("#toc-middle-2"));
        let html = render_book_xhtml(&book).unwrap();
        assert_eq!(html.matches("id=\"toc-middle-1\"").count(), 1);
        assert_eq!(html.matches("id=\"toc-middle-2\"").count(), 1);
    }
    #[test]
    fn middle_headings_and_sections_share_order_hierarchy_and_leaf_indices() {
        let source="青空《あおぞら》［＃「青空」は中見出し］\n［＃章：章／節］\n［＃ここから2字下げ］\n同名［＃「同名」は中見出し］\n［＃ここで字下げ終わり］\n同名［＃「同名」は中見出し］\n本文［＃同行中見出し］途中［＃同行中見出し終わり］続き";
        let (book, d, lines) = import_aozora_with_lines("", source);
        assert!(d.is_empty(), "{d:?}");
        assert_eq!(lines, vec![0, 1, 3, 5, 6]);
        let nodes = for_book(&book);
        assert_eq!(nodes[0].title, "青空");
        assert_eq!(nodes[0].index, 0);
        let children = &nodes[1].children[0].children;
        assert_eq!(
            children
                .iter()
                .map(|n| n.title.as_str())
                .collect::<Vec<_>>(),
            vec!["同名", "同名", "途中"]
        );
        assert_eq!(
            children.iter().map(|n| n.index).collect::<Vec<_>>(),
            vec![2, 3, 4]
        );
        assert_ne!(children[0].href, children[1].href);
        let html = render_book_xhtml(&book).unwrap();
        assert_eq!(html.matches("id=\"toc-middle-").count(), 4);
        assert!(html.contains("青空<rt>あおぞら</rt>"));
        assert!(!serde_json::to_string(&book).unwrap().contains("toc-middle"));
    }
    #[test]
    fn inline_middle_scope_fallbacks_and_other_levels_match_rendered_anchors() {
        let source="大［＃「大」は大見出し］\n小［＃「小」は小見出し］\n［＃窓中見出し］窓《まど》［＃窓中見出し終わり］　本文\n［＃割り注］題［＃「題」は同行中見出し］［＃割り注終わり］";
        let (book, _, _) = import_aozora_with_lines("", source);
        let nodes = for_book(&book);
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].title, "窓");
        assert_eq!(nodes[0].index, 2);
        let html = render_book_xhtml(&book).unwrap();
        assert_eq!(html.matches("id=\"toc-middle-").count(), 1);
        assert!(html.contains("window-heading"));
    }
    #[test]
    fn headings_do_not_merge_with_identically_named_sections_or_each_other() {
        let (book,d)=import_aozora_text("","［＃章：章］\n同名［＃「同名」は中見出し］\n［＃章：章／同名］\n同名［＃「同名」は中見出し］\n［＃章：章／同名］\n後");
        assert!(d.is_empty());
        let nodes = for_book(&book);
        let children = &nodes[0].children;
        assert_eq!(children.len(), 2);
        assert_eq!(children[0].title, "同名");
        assert_eq!(children[1].title, "同名");
        assert_eq!(children[1].children.len(), 1);
        assert_eq!(children[1].index, 2);
        assert_eq!(children[1].children[0].index, 3);
    }
    #[test]
    fn footer_and_chapter_links_keep_local_ordinals_and_resolvable_destinations() {
        use std::io::Read;
        let (book,d)=import_aozora_text("","一［＃「一」は中見出し］\n［＃章：次章］\n二［＃「二」は中見出し］\n［＃本文終わり］\n記録［＃「記録」は中見出し］");
        assert!(d.is_empty());
        let bytes = export_epub(&book).unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut nav = String::new();
        zip.by_name("OEBPS/nav.xhtml")
            .unwrap()
            .read_to_string(&mut nav)
            .unwrap();
        for (file, ids) in [("chapter1", vec![1]), ("chapter2", vec![1, 2])] {
            let mut html = String::new();
            zip.by_name(&format!("OEBPS/text/{file}.xhtml"))
                .unwrap()
                .read_to_string(&mut html)
                .unwrap();
            for id in ids {
                assert!(nav.contains(&format!("text/{file}.xhtml#toc-middle-{id}")));
                assert_eq!(html.matches(&format!("id=\"toc-middle-{id}\"")).count(), 1);
            }
        }
        assert_eq!(book.chapters.len(), 2);
    }
    #[test]
    fn absent_bars_still_resolve_ruby_in_headings_and_adjacent_body_text() {
        for source in [
            "青空《あおぞら》［＃「青空」は中見出し］",
            "山《やま》川《かわ》［＃「山川」は中見出し］",
            "［＃同行中見出し］かな《カナ》［＃同行中見出し終わり］",
            "［＃窓中見出し］letter《レター》［＃窓中見出し終わり］",
        ] {
            assert!(!source.contains('｜'));
            let (book, d) = import_aozora_text("", source);
            assert!(d.is_empty(), "{source}: {d:?}");
            assert_eq!(for_book(&book).len(), 1);
            assert!(!for_book(&book)[0].title.contains('《'));
            assert!(render_book_xhtml(&book).unwrap().contains("<rt>"));
        }
        let parsed = parse_aozora_line("お母《かあ》さん");
        assert!(parsed.diagnostics.is_empty());
        assert_eq!(
            (parsed.block.ranges[0].start, parsed.block.ranges[0].end),
            (1, 2)
        );
        let explicit = parse_aozora_line("｜お母さん《おかあさん》");
        assert!(explicit.diagnostics.is_empty());
        assert_eq!(
            (explicit.block.ranges[0].start, explicit.block.ranges[0].end),
            (0, 4)
        );
    }
}
