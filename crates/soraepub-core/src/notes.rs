use crate::parser::{import_aozora_with_locations, InlineSourceSpan};
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NoteKind {
    Footnote,
    Endnote,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NoteBacklink {
    pub chapter: usize,
    pub reference: usize,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Note {
    pub id: String,
    pub kind: NoteKind,
    pub blocks: Vec<Block>,
    pub number: usize,
    pub chapter: usize,
    pub backlinks: Vec<NoteBacklink>,
    pub source_line: usize,
    pub source_offset: usize,
}
pub(crate) struct Definition {
    pub id: String,
    pub start: usize,
    pub end: usize,
    pub note: Option<Note>,
    pub locations: Vec<Vec<InlineSourceSpan>>,
    pub lines: Vec<usize>,
}
pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
}
fn opening(line: &str) -> Option<(NoteKind, &str)> {
    for (kind, prefix) in [
        (NoteKind::Footnote, "［＃ここから脚注："),
        (NoteKind::Endnote, "［＃ここから文末注："),
    ] {
        if let Some(id) = line.strip_prefix(prefix).and_then(|s| s.strip_suffix('］')) {
            return Some((kind, id));
        }
    }
    None
}
fn closing(line: &str) -> Option<NoteKind> {
    match line {
        "［＃ここで脚注終わり］" => Some(NoteKind::Footnote),
        "［＃ここで文末注終わり］" => Some(NoteKind::Endnote),
        _ => None,
    }
}
fn text_only(block: &Block) -> bool {
    matches!(block,Block::Paragraph(t) if !t.ranges.iter().any(|r|matches!(r.kind,DecorationKind::GaijiImage{..}|DecorationKind::Link{..}|DecorationKind::NoteReference{..}|DecorationKind::RunInHeading|DecorationKind::WindowHeading|DecorationKind::InlineEndAligned)))
}
pub(crate) fn collect(source: &str, trace: bool) -> (Vec<Definition>, Vec<ParseDiagnostic>) {
    let mut rows = Vec::new();
    let mut byte = 0;
    let mut utf16 = 0;
    for line in source.split_inclusive('\n') {
        rows.push((byte, utf16, line));
        byte += line.len();
        utf16 += line.encode_utf16().count();
    }
    let mut defs = Vec::new();
    let mut diagnostics = Vec::new();
    let mut i = 0;
    while i < rows.len() {
        let (start, start16, line) = rows[i];
        let Some((kind, id)) = opening(line.trim_end_matches(['\r', '\n'])) else {
            i += 1;
            continue;
        };
        let mut depth = 1usize;
        let mut j = i + 1;
        let mut nested = false;
        let mut matched = false;
        while j < rows.len() {
            let value = rows[j].2.trim_end_matches(['\r', '\n']);
            if opening(value).is_some() {
                depth += 1;
                nested = true
            }
            if let Some(endkind) = closing(value) {
                depth -= 1;
                if depth == 0 {
                    matched = endkind == kind;
                    break;
                }
            }
            j += 1;
        }
        let end = if j < rows.len() {
            rows[j].0 + rows[j].2.len()
        } else {
            source.len()
        };
        let body_start = start + line.len();
        let body_end = if j < rows.len() {
            rows[j].0
        } else {
            source.len()
        };
        let body = &source[body_start..body_end];
        let mut def = Definition {
            id: id.to_string(),
            start,
            end,
            note: None,
            locations: vec![],
            lines: vec![],
        };
        if valid_id(id) && matched && !nested && !body.trim().is_empty() {
            let (book, d, lines, mut locations) = import_aozora_with_locations("", body, trace);
            let blocks: Vec<_> = book.chapters.into_iter().flat_map(|c| c.blocks).collect();
            if d.is_empty() && blocks.iter().all(text_only) {
                for spans in &mut locations {
                    for s in spans {
                        s.byte_start += body_start;
                        s.byte_end += body_start;
                    }
                }
                def.lines = lines.into_iter().map(|l| l + i + 1).collect();
                def.locations = locations;
                def.note = Some(Note {
                    id: id.into(),
                    kind,
                    blocks,
                    number: 0,
                    chapter: 0,
                    backlinks: vec![],
                    source_line: i,
                    source_offset: start16,
                });
            }
        }
        if def.note.is_none() {
            diagnostics.push(ParseDiagnostic{byte_offset:start,message:"注のID・終了・本文を確認してください。注の入れ子、画像、章・配置等は注本文内では未対応のため原文を残します".into()});
        }
        defs.push(def);
        i = if j < rows.len() { j + 1 } else { rows.len() };
    }
    let mut counts = HashMap::new();
    for d in &defs {
        if valid_id(&d.id) {
            *counts.entry(d.id.clone()).or_insert(0) += 1;
        }
    }
    for d in &mut defs {
        if counts.get(&d.id).is_some_and(|count| *count > 1) {
            d.note = None;
            d.locations.clear();
            d.lines.clear();
            diagnostics.push(ParseDiagnostic {
                byte_offset: d.start,
                message: "注のIDが重複しているため定義を原文のまま残します".into(),
            });
        }
    }
    (defs, diagnostics)
}
pub(crate) fn each_text_mut(blocks: &mut [Block], f: &mut impl FnMut(&mut TextBlock)) {
    for b in blocks {
        match b {
            Block::Paragraph(t)
            | Block::Structured(
                StructuredBlock::Heading { content: t, .. }
                | StructuredBlock::Caption { content: t },
            ) => f(t),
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
            ) => each_text_mut(blocks, f),
            _ => {}
        }
    }
}
pub(crate) fn shift_refs(text: &mut TextBlock, offset: usize) {
    for r in &mut text.ranges {
        if let DecorationKind::NoteReference {
            source_byte_offset, ..
        }
        | DecorationKind::Link {
            source_byte_offset, ..
        } = &mut r.kind
        {
            *source_byte_offset += offset;
        }
    }
}
fn leaf_count(blocks: &[Block]) -> usize {
    blocks
        .iter()
        .map(|b| match b {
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
            ) => leaf_count(blocks),
            _ => 1,
        })
        .sum()
}
pub(crate) fn resolve(
    book: &mut Book,
    defs: &[Definition],
    diagnostics: &mut Vec<ParseDiagnostic>,
    lines: &mut Vec<usize>,
    locations: &mut Vec<Vec<InlineSourceSpan>>,
    trace: bool,
) {
    book.notes = defs.iter().filter_map(|d| d.note.clone()).collect();
    let lookup: HashMap<_, _> = book
        .notes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.clone(), i))
        .collect();
    let last = book.chapters.len().saturating_sub(1);
    let mut number = 0;
    let mut reference = 0;
    for (chapter, c) in book.chapters.iter_mut().enumerate() {
        each_text_mut(&mut c.blocks, &mut |text| {
            let protected: Vec<_> = text
                .ranges
                .iter()
                .filter(|r| {
                    matches!(
                        r.kind,
                        DecorationKind::Ruby
                            | DecorationKind::Warichu
                            | DecorationKind::RunInHeading
                            | DecorationKind::WindowHeading
                    )
                })
                .map(|r| (r.start, r.end))
                .collect();
            for r in &mut text.ranges {
                if let DecorationKind::NoteReference {
                    id,
                    number: n,
                    chapter: target,
                    reference: serial,
                    source_byte_offset,
                } = &mut r.kind
                {
                    let idx = lookup.get(id).copied();
                    if idx.is_none() || protected.iter().any(|&(a, b)| a < r.end && r.start < b) {
                        diagnostics.push(ParseDiagnostic{byte_offset:*source_byte_offset,message:format!("注参照「{id}」の定義がないか、ルビ・割り注等との交差が未対応のため原文を残します")});
                        continue;
                    }
                    let note = &mut book.notes[idx.unwrap()];
                    if note.number == 0 {
                        number += 1;
                        note.number = number;
                        note.chapter = if note.kind == NoteKind::Footnote {
                            chapter
                        } else {
                            last
                        };
                    }
                    reference += 1;
                    *n = note.number;
                    *target = note.chapter;
                    *serial = reference;
                    note.backlinks.push(NoteBacklink { chapter, reference });
                }
            }
        });
    }
    for n in &mut book.notes {
        if n.number == 0 {
            n.chapter = last;
            diagnostics.push(ParseDiagnostic {
                byte_offset: defs
                    .iter()
                    .find(|d| d.note.as_ref().is_some_and(|x| x.id == n.id))
                    .map_or(0, |d| d.start),
                message: format!("注「{}」は本文から参照されていません。巻末に残します", n.id),
            });
        }
    }
    book.notes.sort_by_key(|n| {
        (
            n.chapter,
            if n.kind == NoteKind::Footnote { 0 } else { 1 },
            if n.number == 0 { usize::MAX } else { n.number },
        )
    });
    let old_lines = std::mem::take(lines);
    let old_locations = std::mem::take(locations);
    let mut index = 0;
    for (chapter, c) in book.chapters.iter().enumerate() {
        let count = leaf_count(&c.blocks);
        lines.extend_from_slice(&old_lines[index..index + count]);
        if trace {
            locations.extend_from_slice(&old_locations[index..index + count]);
        }
        index += count;
        for note in book.notes.iter().filter(|n| n.chapter == chapter) {
            let d = defs
                .iter()
                .find(|d| d.note.as_ref().is_some_and(|n| n.id == note.id))
                .unwrap();
            lines.extend_from_slice(&d.lines);
            if trace {
                locations.extend_from_slice(&d.locations);
            }
        }
    }
}
pub(crate) fn reference(
    id: &str,
    number: usize,
    chapter: usize,
    serial: usize,
    length: usize,
) -> String {
    format!("<a class=\"note-ref\" id=\"note-ref-{serial}\" href=\"chapter{}.xhtml#note-{id}\" epub:type=\"noteref\" role=\"doc-noteref\" data-note-id=\"{id}\" data-source-length=\"{length}\">[{}]</a>",chapter+1,crate::render::automatic_number(number))
}
/// 原稿/保存用Bookは変えず、EPUB内だけ参照と注を一対一にする。
/// 最初のIDは保持し、追加IDは利用者の全注IDとの衝突を避ける。
pub(crate) fn for_export(book: &Book) -> std::borrow::Cow<'_, Book> {
    if book.notes.iter().all(|n| n.backlinks.len() <= 1) {
        return std::borrow::Cow::Borrowed(book);
    }
    let mut output = book.clone();
    let mut used: HashSet<String> = book.notes.iter().map(|n| n.id.clone()).collect();
    let mut targets = HashMap::new();
    output.notes.clear();
    for note in &book.notes {
        if note.backlinks.is_empty() {
            output.notes.push(note.clone());
        }
        for (index, backlink) in note.backlinks.iter().enumerate() {
            let mut copy = note.clone();
            if index > 0 {
                let base = format!("sora-note-{}", backlink.reference);
                let mut id = base.clone();
                let mut suffix = 0;
                while !used.insert(id.clone()) {
                    suffix += 1;
                    id = format!("{base}-{suffix}");
                }
                copy.id = id;
            }
            if note.kind == NoteKind::Footnote {
                copy.chapter = backlink.chapter;
            }
            copy.backlinks = vec![backlink.clone()];
            targets.insert(backlink.reference, (copy.id.clone(), copy.chapter));
            output.notes.push(copy);
        }
    }
    for chapter in &mut output.chapters {
        each_text_mut(&mut chapter.blocks, &mut |text| {
            for range in &mut text.ranges {
                if let DecorationKind::NoteReference {
                    id,
                    chapter,
                    reference,
                    ..
                } = &mut range.kind
                {
                    if let Some((target_id, target_chapter)) = targets.get(reference) {
                        id.clone_from(target_id);
                        *chapter = *target_chapter;
                    }
                }
            }
        });
    }
    std::borrow::Cow::Owned(output)
}

pub(crate) fn render(book: &Book, chapter: usize) -> Result<String, RenderError> {
    let mut out = String::new();
    let mut previous = None;
    for n in book.notes.iter().filter(|n| n.chapter == chapter) {
        if !valid_id(&n.id) {
            return Err(RenderError::InvalidMetadata("注のIDが不正です".into()));
        }
        if previous != Some(n.kind) {
            if previous.is_some() {
                if previous == Some(NoteKind::Endnote) {
                    out.push_str("</div>");
                }
                out.push_str("</section>");
            }
            out.push_str(if n.kind==NoteKind::Footnote{"<section class=\"book-notes footnotes\" epub:type=\"footnotes\"><div class=\"notes-heading\" role=\"heading\" aria-level=\"2\">脚注</div>"}else{"<section class=\"book-notes endnotes\" epub:type=\"endnotes\" role=\"doc-endnotes\"><div class=\"notes-heading\" role=\"heading\" aria-level=\"2\">文末注</div>"});
            if n.kind == NoteKind::Endnote {
                out.push_str("<div class=\"endnotes-list\" role=\"list\">");
            }
            previous = Some(n.kind);
        }
        let tag = if n.kind == NoteKind::Footnote && n.number > 0 {
            "aside"
        } else {
            "div"
        };
        let (semantic, role) = if n.kind == NoteKind::Footnote {
            ("footnote", "doc-footnote")
        } else {
            ("endnote", "listitem")
        };
        out.push_str(&format!("<{tag} class=\"book-note\" id=\"note-{}\" epub:type=\"{semantic}\" role=\"{role}\" data-note-id=\"{}\"><div class=\"note-label\">[{}]</div>",n.id,n.id,if n.number==0{n.id.clone()}else{crate::render::automatic_number(n.number)}));
        for b in &n.blocks {
            out.push_str(&render_block(b)?);
        }
        out.push_str("<div class=\"note-backlinks\">");
        if let Some(b) = n.backlinks.first() {
            out.push_str(&format!("<a epub:type=\"backlink\" role=\"doc-backlink\" href=\"chapter{}.xhtml#note-ref-{}\">本文へ戻る</a>",b.chapter+1,b.reference));
        }
        out.push_str(&format!("</div></{tag}>"));
    }
    if previous.is_some() {
        if previous == Some(NoteKind::Endnote) {
            out.push_str("</div>");
        }
        out.push_str("</section>");
    }
    Ok(out)
}
pub(crate) fn validate(book: &Book) -> Result<(), RenderError> {
    let mut ids = HashSet::new();
    let mut error = false;
    for n in &book.notes {
        if !valid_id(&n.id)
            || !ids.insert(&n.id)
            || n.chapter >= book.chapters.len()
            || !n.blocks.iter().all(text_only)
        {
            error = true
        }
    }
    let mut refs = HashSet::new();
    for (origin, c) in book.chapters.iter().enumerate() {
        let mut blocks = c.blocks.clone();
        each_text_mut(&mut blocks, &mut |t| {
            for r in &t.ranges {
                if let DecorationKind::NoteReference {
                    id,
                    number,
                    chapter,
                    reference,
                    ..
                } = &r.kind
                {
                    if *number > 0 {
                        let note = book.notes.iter().find(|n| n.id == *id);
                        if *reference == 0
                            || !refs.insert(*reference)
                            || !note.is_some_and(|n| {
                                n.number == *number
                                    && n.chapter == *chapter
                                    && n.backlinks.contains(&NoteBacklink {
                                        chapter: origin,
                                        reference: *reference,
                                    })
                            })
                        {
                            error = true
                        }
                    }
                }
            }
        });
    }
    let mut backlinks = HashSet::new();
    for n in &book.notes {
        for b in &n.backlinks {
            if !refs.contains(&b.reference)
                || !backlinks.insert(b.reference)
                || b.chapter >= book.chapters.len()
            {
                error = true
            }
        }
    }
    if refs.len() != backlinks.len() {
        error = true
    }
    if error {
        Err(RenderError::InvalidMetadata(
            "注の定義・リンク先・戻り先が不正です".into(),
        ))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SOURCE:&str="［＃章：第一章］\n本文［＃注参照：f1］と末注［＃注参照：e1］。\n［＃章：第二章］\n再参照［＃注参照：f1］。\n［＃ここから脚注：f1］\n漢字《かんじ》と［＃太字］説明［＃太字終わり］。\n［＃ここで脚注終わり］\n［＃ここから文末注：e1］\n文末の注。\n［＃ここで文末注終わり］";
    #[test]
    fn notes_share_numbers_across_chapters_and_have_all_backlinks() {
        let (b, d, lines, maps) = import_aozora_with_locations("本", SOURCE, true);
        assert!(d.is_empty(), "{d:?}");
        assert_eq!(b.notes.len(), 2);
        let f = b.notes.iter().find(|n| n.id == "f1").unwrap();
        assert_eq!(f.number, 1);
        assert_eq!(f.backlinks.len(), 2);
        assert_eq!(f.chapter, 0);
        let e = b.notes.iter().find(|n| n.id == "e1").unwrap();
        assert_eq!(e.number, 2);
        assert_eq!(e.chapter, b.chapters.len() - 1);
        assert_eq!(lines.len(), maps.len());
        let html = render_book_xhtml(&b).unwrap();
        assert!(html.contains("<ruby>"));
        assert_eq!(html.matches("id=\"note-f1\"").count(), 1);
        assert!(html.contains("href=\"#note-ref-1\""));
        assert!(!html.contains("href=\"#note-ref-3\""));
        let bytes = export_epub(&b).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        use std::io::Read;
        let mut first = String::new();
        zip.by_name("OEBPS/text/chapter1.xhtml")
            .unwrap()
            .read_to_string(&mut first)
            .unwrap();
        assert!(first.contains("href=\"chapter2.xhtml#note-e1\""));
        assert!(!first.contains("href=\"chapter2.xhtml#note-ref-3\""));
        let mut second = String::new();
        zip.by_name("OEBPS/text/chapter2.xhtml")
            .unwrap()
            .read_to_string(&mut second)
            .unwrap();
        assert!(second.contains("id=\"note-e1\""));
        assert!(second.contains("href=\"chapter2.xhtml#note-ref-3\""));
        let round: Book = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        assert_eq!(render_book_xhtml(&round).unwrap(), html);
    }
    #[test]
    fn invalid_candidates_preserve_entire_original_and_images() {
        for s in ["［＃ここから脚注：x］\n本文\n", "［＃ここから脚注：x］\n［＃挿絵（a.png）入る］\n［＃ここで脚注終わり］", "［＃ここから脚注：x］\n［＃ここから脚注：y］\n本文\n［＃ここで脚注終わり］\n［＃ここで脚注終わり］", "［＃ここから脚注：x］\n一\n［＃ここで脚注終わり］\n［＃ここから脚注：x］\n二\n［＃ここで脚注終わり］"] {
            let (b,d)=import_aozora_text("",s);assert!(b.notes.is_empty());assert!(!d.is_empty());let h=render_book_xhtml(&b).unwrap();assert!(!h.contains("<img"));assert!(h.contains("［＃ここから脚注：x］"));assert!(!export_epub(&b).unwrap().is_empty());
        }
        let (b,d)=import_aozora_text("","［＃ここから脚注：x］\n［＃同行中見出し］見出し［＃同行中見出し終わり］\n［＃ここで脚注終わり］");
        assert!(b.notes.is_empty());
        assert!(!d.is_empty());
        let (b,d)=import_aozora_text("","本文［＃注参照：x］\n［＃ここから脚注：x］\n有効な本文\n［＃ここで脚注終わり］\n［＃ここから脚注：x］\n［＃挿絵（a.png）入る］\n［＃ここで脚注終わり］");
        assert!(b.notes.is_empty());
        assert!(d.iter().any(|d| d.message.contains("重複")));
        assert!(render_book_xhtml(&b).unwrap().contains("［＃注参照：x］"));
        let (b, d) = import_aozora_text("", "先頭😀本文［＃注参照：missing］");
        assert_eq!(d[0].byte_offset, "先頭😀本文".len());
        assert!(render_book_xhtml(&b)
            .unwrap()
            .contains("［＃注参照：missing］"));
    }
    #[test]
    fn heading_indices_and_source_lines_include_appended_notes() {
        let (b, d, lines) = import_aozora_with_lines("", SOURCE);
        assert!(d.is_empty());
        let nodes = navigation::for_book(&b);
        assert_eq!(lines[nodes[1].index], 2);
        assert_eq!(lines.len(), 6);
        let (b,d)=import_aozora_text("","［＃中見出し］序［＃注参照：n1］［＃中見出し終わり］\n［＃ここから脚注：n1］\n注\n［＃ここで脚注終わり］");
        assert!(d.is_empty(), "{d:?}");
        assert_eq!(navigation::for_book(&b)[0].title, "序");
    }
}
