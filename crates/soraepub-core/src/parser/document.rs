//! 文書全体の解析。構造範囲・診断順序・元原稿の行/文字位置を保つ。
use super::*;

/// Convert a plain Aozora text document to a single chapter without dropping
/// unsupported annotations. Byte offsets in diagnostics are document-relative.
pub fn import_aozora_text(title: &str, source: &str) -> (Book, Vec<ParseDiagnostic>) {
    let (book, diagnostics, _) = import_aozora_with_lines(title, source);
    (book, diagnostics)
}

/// 文書と診断、および描画される各ブロックの元原稿行（0始まり）を返す。
pub fn import_aozora_with_lines(
    title: &str,
    source: &str,
) -> (Book, Vec<ParseDiagnostic>, Vec<usize>) {
    let (book, diagnostics, lines, _) = import_aozora_with_locations(title, source, false);
    (book, diagnostics, lines)
}
pub(crate) fn import_aozora_with_locations(
    title: &str,
    source: &str,
    trace: bool,
) -> (
    Book,
    Vec<ParseDiagnostic>,
    Vec<usize>,
    Vec<Vec<InlineSourceSpan>>,
) {
    let mut blocks = Vec::new();
    let mut chapters = Vec::new();
    let mut chapter_title = title.to_string();
    let mut root: Option<String> = None;
    let mut section_count = 0;
    let (definitions, mut diagnostics) = notes::collect(source, trace);
    let mut lines = Vec::new();
    let mut locations = Vec::new();
    let mut offset = 0;
    let mut line_index = 0;
    let excluded: Vec<_> = definitions.iter().map(|d| (d.start, d.end)).collect();
    let paired_layout_starts = explicitly_paired_layout_starts(source, &excluded);
    let mut indents: Vec<(Layout, usize, Vec<Block>)> = Vec::new();
    let mut active = Vec::new();
    let mut heading = None;
    let mut heading_group = None;
    let mut completed_heading_groups = std::collections::HashSet::new();
    let mut after_text = false;
    let mut inline_scope_end = 0;
    for (segment, blank_line) in source_parts(source) {
        if offset < inline_scope_end {
            if segment.ends_with('\u{c}') {
                close_page_center(&mut blocks, &mut indents, &mut diagnostics);
                blocks.push(StructuredBlock::PageBreak.into());
                if trace {
                    locations.push(Vec::new());
                }
                lines.push(line_index);
            }
            if segment.ends_with('\n') {
                line_index += 1;
            }
            offset += segment.len();
            continue;
        }
        if let Some(def) = definitions
            .iter()
            .find(|d| d.start <= offset && offset < d.end)
        {
            if offset == def.start && def.note.is_none() {
                let value = source[def.start..def.end].trim_end_matches(['\r', '\n']);
                blocks.push(
                    TextBlock {
                        text: value.into(),
                        ranges: vec![],
                    }
                    .into(),
                );
                lines.push(line_index);
                if trace {
                    locations.push(vec![InlineSourceSpan {
                        start: 0,
                        end: value.encode_utf16().count(),
                        byte_start: def.start,
                        byte_end: def.start + value.len(),
                        literal: true,
                    }]);
                }
            }
            if segment.ends_with('\n') {
                line_index += 1
            }
            offset += segment.len();
            continue;
        }
        let form_feed = segment.ends_with('\u{c}');
        let line = segment.trim_end_matches(['\r', '\n', '\u{c}']);
        if let Some(kind) = inline_scopes::opening(line).filter(|_| blank_line) {
            let scope = inline_scopes::parse(
                source,
                offset,
                line_index,
                &active,
                heading.is_none(),
                trace,
                kind,
            );
            blocks.extend(scope.blocks);
            diagnostics.extend(scope.diagnostics);
            lines.extend(scope.lines);
            locations.extend(scope.locations);
            inline_scope_end = scope.end;
            if form_feed {
                close_page_center(&mut blocks, &mut indents, &mut diagnostics);
                blocks.push(StructuredBlock::PageBreak.into());
                if trace {
                    locations.push(Vec::new());
                }
                lines.push(line_index);
            }
            if segment.ends_with('\n') {
                line_index += 1;
            }
            offset += segment.len();
            continue;
        }
        for (at, c) in line.char_indices().filter(|(_, c)| !xml_char(*c)) {
            diagnostics.push(ParseDiagnostic {
                byte_offset: offset + at,
                message: format!("XMLで使用できない制御文字 U+{:04X} を置換します", c as u32),
            });
        }
        let indent = line
            .strip_prefix("［＃ここから")
            .and_then(|s| s.strip_suffix('］'))
            .and_then(layout_note);
        let layout_end = line
            .strip_prefix("［＃ここで")
            .and_then(|s| s.strip_suffix("終わり］"));
        let open_heading = line
            .strip_prefix("［＃ここから")
            .and_then(|s| s.strip_suffix('］'))
            .and_then(heading_level);
        let close_heading = line
            .strip_prefix("［＃ここで")
            .and_then(|s| s.strip_suffix("終わり］"))
            .and_then(heading_level);
        let mut emitted = false;
        let mut block_spans = Vec::new();
        if matches!(
            line,
            "［＃ページの左右中央］" | "［＃改ページ］" | "［＃改丁］" | "［＃改見開き］"
        ) || section_note(line).is_some()
        {
            close_page_center(&mut blocks, &mut indents, &mut diagnostics);
        }
        if let Some(id) = line
            .strip_prefix("［＃参照先：")
            .and_then(|s| s.strip_suffix('］'))
            .filter(|id| {
                notes::valid_id(id) && blank_line && heading.is_none() && active.is_empty()
            })
        {
            blocks.push(
                StructuredBlock::ReferenceTarget {
                    id: id.into(),
                    source_byte_offset: offset,
                }
                .into(),
            );
            block_spans.push(InlineSourceSpan {
                start: 0,
                end: line.encode_utf16().count(),
                byte_start: offset,
                byte_end: offset + line.len(),
                literal: true,
            });
            emitted = true;
        } else if line == "［＃本文終わり］"
            && blank_line
            && !after_text
            && indents.is_empty()
            && active.is_empty()
            && heading.is_none()
        {
            blocks.push(StructuredBlock::BodyEnd.into());
            after_text = true;
            emitted = true;
        } else if line == "［＃ページの左右中央］" {
            if indents.is_empty() {
                indents.push((Layout::PageCenter, offset, std::mem::take(&mut blocks)));
            } else {
                blocks.push(
                    TextBlock {
                        text: line.into(),
                        ranges: vec![],
                    }
                    .into(),
                );
                diagnostics.push(ParseDiagnostic {
                    byte_offset: offset,
                    message: "ページの左右中央は配置注記の外で指定してください".into(),
                });
                emitted = true;
            }
        } else if let Some((path, image)) = section_note(line) {
            while let Some((em, start, mut parent)) = indents.pop() {
                diagnostics.push(ParseDiagnostic {
                    byte_offset: start,
                    message: "章指定の前に配置注記の終了がありません".into(),
                });
                parent.push(em.wrap(blocks));
                blocks = parent;
            }
            for (_, note) in active.drain(..) {
                diagnostics.push(ParseDiagnostic {
                    byte_offset: offset,
                    message: format!("章指定の前に終了注記がありません: {note}"),
                });
            }
            if heading.take().is_some() {
                heading_group = None;
                diagnostics.push(ParseDiagnostic {
                    byte_offset: offset,
                    message: "章指定の前に見出しの終了注記がありません".into(),
                });
            }
            if root.as_ref() != Some(&path[0]) {
                if !blocks.is_empty() {
                    chapters.push(Chapter {
                        id: format!("chapter{}", chapters.len() + 1),
                        title: chapter_title.clone(),
                        blocks: std::mem::take(&mut blocks),
                    });
                }
                chapter_title = path[0].clone();
                root = Some(path[0].clone());
            }
            section_count += 1;
            blocks.push(
                StructuredBlock::SectionStart {
                    path,
                    anchor: format!("section{section_count}"),
                    image,
                }
                .into(),
            );
            emitted = true;
        } else if let Some(em) = indent {
            if em.is_indent_run()
                && indents.last().is_some_and(|(kind, start, _)| {
                    kind.is_indent_run() && !paired_layout_starts.contains(start)
                })
            {
                let (previous, _, mut parent) = indents.pop().unwrap();
                parent.push(previous.wrap(blocks));
                blocks = parent;
            }
            indents.push((em, offset, std::mem::take(&mut blocks)));
        } else if layout_end
            .is_some_and(|name| indents.last().is_some_and(|(kind, _, _)| kind.closes(name)))
        {
            let (em, _, mut parent) = indents.pop().unwrap();
            parent.push(em.wrap(blocks));
            blocks = parent;
        } else if open_heading.is_some() && heading.is_none() {
            heading = open_heading;
            heading_group = Some(offset);
        } else if close_heading.is_some() && heading == close_heading {
            if let Some(group) = heading_group.take() {
                completed_heading_groups.insert(group);
            }
            heading = None;
        } else if let Some((style, length_em)) =
            separator_note(line).filter(|_| heading.is_none() && active.is_empty())
        {
            blocks.push(StructuredBlock::Separator { style, length_em }.into());
            emitted = true;
        } else if let Some((path, alt, caption)) = illustration(line) {
            blocks.push(StructuredBlock::Illustration { path, alt, caption }.into());
            emitted = true;
        } else if let Some(content) = caption_content(line).filter(|_| heading.is_none()) {
            let (mut parsed, mut spans) = parse_inline_traced(content, &mut active, true, trace);
            let inner_offset = content.as_ptr() as usize - line.as_ptr() as usize;
            notes::shift_refs(&mut parsed.block, offset + inner_offset);
            for span in &mut spans {
                span.byte_start += offset + inner_offset;
                span.byte_end += offset + inner_offset;
            }
            block_spans = spans;
            diagnostics.extend(parsed.diagnostics.into_iter().map(|mut d| {
                d.byte_offset += offset + inner_offset;
                d
            }));
            blocks.push(
                StructuredBlock::Caption {
                    content: parsed.block,
                }
                .into(),
            );
            emitted = true;
        } else if matches!(line, "［＃改ページ］" | "［＃改丁］" | "［＃改見開き］")
        {
            blocks.push(StructuredBlock::PageBreak.into());
            emitted = true;
        } else if !line.is_empty() || (blank_line && (segment == "\n" || segment == "\r\n")) {
            let mut line_layouts = Vec::new();
            let mut content = line;
            while let Some((kind, rest)) = leading_line_layout(content) {
                line_layouts.push(kind);
                content = rest;
            }
            let heading_input = content;
            let mut level = heading;
            for (name, n) in [("大見出し", 2), ("中見出し", 3), ("小見出し", 4)] {
                let suffix = format!("［＃{name}］");
                let end = format!("［＃{name}終わり］");
                let start = format!("［＃{name}］");
                if let Some(inner) = heading_input
                    .strip_prefix(&start)
                    .and_then(|s| s.strip_suffix(&end))
                {
                    content = inner;
                    level = Some(n);
                    break;
                }
                if let Some(inner) = heading_input.strip_suffix(&suffix) {
                    content = inner;
                    level = Some(n);
                    break;
                }
                let target_suffix = format!("」は{name}］");
                if let Some(note) = heading_input.rfind("［＃「") {
                    if let Some(target) =
                        heading_input[note + "［＃「".len()..].strip_suffix(&target_suffix)
                    {
                        // Aozora target headings name displayed text, excluding ruby notation.
                        let candidate = &heading_input[..note];
                        if candidate == target
                            || parse_inline(candidate, &mut active.clone(), true)
                                .block
                                .text
                                == target
                        {
                            content = &heading_input[..note];
                            level = Some(n);
                            break;
                        }
                    }
                }
            }
            if level.is_some() {
                while let Some((kind, rest)) = leading_line_layout(content) {
                    line_layouts.push(kind);
                    content = rest;
                }
            }
            let (mut parsed, mut spans) = parse_inline_traced(content, &mut active, true, trace);
            notes::shift_refs(
                &mut parsed.block,
                offset + (content.as_ptr() as usize - line.as_ptr() as usize),
            );
            for span in &mut spans {
                let shift = offset + (content.as_ptr() as usize - line.as_ptr() as usize);
                span.byte_start += shift;
                span.byte_end += shift;
            }
            block_spans = spans;
            diagnostics.extend(parsed.diagnostics.into_iter().map(|mut d| {
                d.byte_offset += offset + (content.as_ptr() as usize - line.as_ptr() as usize);
                d
            }));
            if !parsed.block.text.is_empty() || line.is_empty() {
                let block: Block = if let Some(level) = level {
                    StructuredBlock::Heading {
                        level,
                        content: parsed.block,
                        group: if Some(level) == heading {
                            heading_group
                        } else {
                            None
                        },
                    }
                    .into()
                } else {
                    parsed.block.into()
                };
                let block = line_layouts
                    .into_iter()
                    .rev()
                    .fold(block, |block, kind| kind.wrap(vec![block]));
                blocks.push(block);
                emitted = true;
            }
        }
        if emitted {
            if trace {
                locations.push(block_spans);
            }
            lines.push(line_index);
        }
        if form_feed {
            close_page_center(&mut blocks, &mut indents, &mut diagnostics);
            blocks.push(StructuredBlock::PageBreak.into());
            if trace {
                locations.push(Vec::new());
            }
            lines.push(line_index);
        }
        if segment.ends_with('\n') {
            line_index += 1;
        }
        offset += segment.len();
    }
    close_page_center(&mut blocks, &mut indents, &mut diagnostics);
    for (_, note) in active {
        diagnostics.push(ParseDiagnostic {
            byte_offset: source.len(),
            message: format!("終了注記がありません: {note}"),
        });
    }
    if heading.is_some() {
        diagnostics.push(ParseDiagnostic {
            byte_offset: source.len(),
            message: "見出しの終了注記がありません".into(),
        });
    }
    while let Some((em, start, mut parent)) = indents.pop() {
        diagnostics.push(ParseDiagnostic {
            byte_offset: start,
            message: "配置注記の終了がありません".into(),
        });
        parent.push(em.wrap(blocks));
        blocks = parent;
    }
    diagnostics.sort_by_key(|d| d.byte_offset);
    if !blocks.is_empty() || chapters.is_empty() {
        chapters.push(Chapter {
            id: format!("chapter{}", chapters.len() + 1),
            title: chapter_title,
            blocks,
        });
    }
    let mut in_after_text = false;
    for chapter in &mut chapters {
        let split = if in_after_text {
            Some(0)
        } else {
            chapter
                .blocks
                .iter()
                .position(|b| matches!(b, Block::Structured(StructuredBlock::BodyEnd)))
        };
        if let Some(at) = split {
            in_after_text = true;
            let tail = chapter.blocks.split_off(at);
            chapter
                .blocks
                .push(StructuredBlock::AfterText { blocks: tail }.into());
        }
    }
    let mut book = Book {
        title: title.into(),
        chapters,
        ..Book::default()
    };
    fn discard_unclosed_groups(blocks: &mut [Block], completed: &std::collections::HashSet<usize>) {
        for block in blocks {
            if let Block::Structured(StructuredBlock::Heading { group, .. }) = block {
                if group.is_some_and(|id| !completed.contains(&id)) {
                    *group = None;
                }
            }
            if let Some(children) = crate::illustrations::children_mut(block) {
                discard_unclosed_groups(children, completed);
            }
        }
    }
    for chapter in &mut book.chapters {
        discard_unclosed_groups(&mut chapter.blocks, &completed_heading_groups);
    }
    notes::resolve(
        &mut book,
        &definitions,
        &mut diagnostics,
        &mut lines,
        &mut locations,
        trace,
    );
    crate::links::resolve(&mut book, &mut diagnostics);
    diagnostics.sort_by_key(|d| d.byte_offset);
    (book, diagnostics, lines, locations)
}
