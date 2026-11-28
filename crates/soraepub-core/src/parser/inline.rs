//! 行内の注記・ルビ・外字と、表示文字から元原稿への位置対応。
mod annotations;
mod editorial;
mod gaiji;
mod kunten;
mod references;
mod ruby;
use super::*;
use annotations::{annotation_side, annotation_value, apply_decoration_note};
use editorial::{apply_editorial_note, editorial_candidate};
use gaiji::apply_gaiji;
pub(crate) use gaiji::{image_gaiji, valid_gaiji_path};
use kunten::apply_kunten;
pub(crate) use kunten::{is_kunten, kunten_parent, range_intersects, valid_kunten_value};
use references::apply_reference;
use ruby::{
    apply_paired_ruby, has_ruby_notation, implicit_ruby_start, is_kanji, kana_mark,
    paired_ruby_start, ruby_conflicts, ruby_script, target_ruby_note,
};

fn char_len(s: &str) -> usize {
    s.chars().count()
}

fn inline_end_margin(note: &str) -> Option<u16> {
    if note == "地付き" {
        Some(0)
    } else {
        aozora_number(note.strip_prefix("地から")?.strip_suffix("字上げ")?)
    }
}

fn crosses_inline_end(ranges: &[DecorationRange], start: usize, end: usize) -> bool {
    ranges
        .iter()
        .any(|r| r.kind == DecorationKind::InlineEndAligned && start < r.start && r.start < end)
}

fn push_iteration(text: &mut String, ranges: &mut Vec<DecorationRange>, mark: char) {
    let start = char_len(text);
    text.push(mark);
    ranges.push(DecorationRange {
        start,
        end: start + 1,
        kind: DecorationKind::IterationMark,
        value: None,
        side: None,
    });
}

// Forward references never select text inside literal annotations.
fn visible_target(text: &str, ranges: &[DecorationRange], target: &str) -> Option<usize> {
    if target.is_empty() {
        return None;
    }
    let mut raw_notes = Vec::new();
    let mut cursor = 0;
    while let Some(at) = text[cursor..].find("［＃") {
        let start = cursor + at;
        let end =
            annotation_end(&text[start..]).map_or(text.len(), |end| start + end + '］'.len_utf8());
        raw_notes.push((start, end));
        cursor = end;
    }
    text.rmatch_indices(target).find_map(|(at, _)| {
        if raw_notes
            .iter()
            .any(|(start, end)| *start < at + target.len() && at < *end)
        {
            return None;
        }
        let start = char_len(&text[..at]);
        let end = start + char_len(target);
        (!ranges
            .iter()
            .any(|r| r.kind == DecorationKind::EditorialNote && r.start < end && start < r.end))
        .then_some(at)
    })
}

/// Parse common Aozora inline notation into independent ranges.
/// Supported: explicit/implicit ruby, target-text annotations, and paired
/// start/end spans. Unrecognized annotations remain as literal source text
/// with diagnostics. Unclosed ruby bases are reported as diagnostics.
pub fn parse_aozora_line(input: &str) -> ParsedAozoraBlock {
    parse_inline(input, &mut Vec::new(), false)
}
#[derive(Debug, Clone)]
pub(crate) struct InlineSourceSpan {
    pub start: usize,
    pub end: usize,
    pub byte_start: usize,
    pub byte_end: usize,
    pub literal: bool,
}
fn record_source_span(
    spans: &mut Vec<InlineSourceSpan>,
    output: &str,
    raw: &str,
    from: usize,
    to: usize,
    logical: &mut usize,
) {
    if output.is_empty() {
        return;
    }
    let end = *logical + output.encode_utf16().count();
    let literal = raw.get(from..to) == Some(output);
    if let Some(last) = spans
        .last_mut()
        .filter(|last| literal && last.literal && last.byte_end == from)
    {
        last.end = end;
        last.byte_end = to;
    } else {
        spans.push(InlineSourceSpan {
            start: *logical,
            end,
            byte_start: from,
            byte_end: to,
            literal,
        });
    }
    *logical = end;
}
pub(crate) fn parse_inline(
    input: &str,
    active: &mut Vec<(DecorationKind, String)>,
    multiline: bool,
) -> ParsedAozoraBlock {
    parse_inline_traced(input, active, multiline, false).0
}
pub(crate) fn parse_inline_traced(
    input: &str,
    active: &mut Vec<(DecorationKind, String)>,
    multiline: bool,
    trace: bool,
) -> (ParsedAozoraBlock, Vec<InlineSourceSpan>) {
    let mut text = String::new();
    let mut ranges: Vec<DecorationRange> = Vec::new();
    let mut diagnostics = Vec::new();
    let mut stack: Vec<(DecorationKind, usize, String)> = active
        .drain(..)
        .map(|(kind, note)| (kind, 0, note))
        .collect();
    let mut pos = 0;
    let mut explicit_ruby: Option<usize> = None;
    let mut inline_end_source = None;
    let mut spans = Vec::new();
    let mut logical = 0;
    'parse: while pos < input.len() {
        let previous_text = text.len();
        let previous_pos = pos;
        macro_rules! next {
            () => {{
                if trace {
                    record_source_span(
                        &mut spans,
                        &text[previous_text..],
                        input,
                        previous_pos,
                        pos,
                        &mut logical,
                    );
                }
                continue 'parse;
            }};
        }

        let rest = &input[pos..];
        if let Some(literal) = rest.strip_prefix("《《") {
            if let Some(close) = literal.find("》》") {
                text.push('《');
                text.push_str(&literal[..close]);
                text.push('》');
                pos += "《《".len() + close + "》》".len();
                next!();
            }
        }
        if let Some((len, value)) = accents::candidate(rest) {
            match value {
                Ok(value) => text.push_str(&value),
                Err(()) => {
                    text.push_str(&rest[..len]);
                    diagnostics.push(ParseDiagnostic {
                        byte_offset: pos,
                        message: "未対応または未終了のアクセント分解範囲のため原文を残します"
                            .into(),
                    });
                }
            }
            pos += len;
            next!();
        }
        if let Some((raw, mark)) = [
            ("／″＼", '〲'),
            ("／＼", '〱'),
            ("〳〵", '〱'),
            ("〴〵", '〲'),
            ("〱", '〱'),
            ("〲", '〲'),
        ]
        .into_iter()
        .find(|(raw, _)| rest.starts_with(raw))
        {
            push_iteration(&mut text, &mut ranges, mark);
            pos += raw.len();
            next!();
        }
        if let Some(next_pos) = apply_gaiji(rest, pos, &mut text, &mut ranges, &mut diagnostics) {
            pos = next_pos;
            next!();
        }
        if rest.starts_with('｜') || rest.starts_with('|') {
            // Preserve an unmatched base delimiter as literal text.
            let marker = rest.chars().next().unwrap();
            if has_ruby_notation(&rest[marker.len_utf8()..]) {
                explicit_ruby = Some(text.len());
            } else {
                text.push(marker);
            }
            pos += marker.len_utf8();
            next!();
        }
        if rest.starts_with('《') {
            if let Some(close) = rest.find('》') {
                let reading = &rest['《'.len_utf8()..close];
                let start = if let Some(mark) = explicit_ruby.take() {
                    if mark < text.len() {
                        Some(char_len(&text[..mark]))
                    } else {
                        None
                    }
                } else {
                    implicit_ruby_start(&text, &ranges)
                };
                if let Some(start) = start {
                    if start < char_len(&text) {
                        let range = DecorationRange {
                            start,
                            end: char_len(&text),
                            kind: DecorationKind::Ruby,
                            value: Some(reading.to_string()),
                            side: None,
                        };
                        if ruby_conflicts(&ranges, &range) {
                            diagnostics.push(ParseDiagnostic {
                                byte_offset: pos,
                                message: "ルビの範囲が重なるため注記を本文に残します".into(),
                            });
                            text.push_str(&rest[..close + '》'.len_utf8()]);
                        } else {
                            ranges.push(range);
                        }
                    } else {
                        diagnostics.push(ParseDiagnostic {
                            byte_offset: pos,
                            message: "ルビの親文字が空です".into(),
                        });
                    }
                } else {
                    diagnostics.push(ParseDiagnostic {
                        byte_offset: pos,
                        message: "ルビの親文字が見つかりません".into(),
                    });
                    text.push_str(&rest[..close + '》'.len_utf8()]);
                }
                pos += close + '》'.len_utf8();
                next!();
            }
        }
        if let Some(annotation) = rest.strip_prefix("［＃") {
            if annotation_end(rest).is_none()
                && (annotation.starts_with("地付き") || annotation.starts_with("地から"))
            {
                text.push_str(rest);
                diagnostics.push(ParseDiagnostic {
                    byte_offset: pos,
                    message: "未終了の行中地付き注記のため原文を残します".into(),
                });
                pos = input.len();
                next!();
            }
            if annotation_end(rest).is_none() && editorial_candidate(annotation) {
                text.push_str(rest);
                diagnostics.push(ParseDiagnostic {
                    byte_offset: pos,
                    message: "未終了の訂正・ママ注記のため原文を残します".into(),
                });
                pos = input.len();
                next!();
            }
            if annotation_end(rest).is_none()
                && (rest.starts_with("［＃（")
                    || valid_kunten_value(&DecorationKind::Kaeriten, annotation))
            {
                text.push_str(rest);
                diagnostics.push(ParseDiagnostic {
                    byte_offset: pos,
                    message: "未終了の訓点注記のため原文を残します".into(),
                });
                pos = input.len();
                next!();
            }
            if let Some(close) = annotation_end(rest) {
                let raw = &rest[..close + '］'.len_utf8()];
                let note = &rest["［＃".len()..close];
                if apply_reference(note, raw, pos, &mut text, &mut ranges) {
                    pos += raw.len();
                    next!();
                }
                if let Some(em) = inline_end_margin(note) {
                    if inline_end_source.is_some()
                        || stack.iter().any(|(kind, _, _)| {
                            *kind == DecorationKind::Warichu || is_inline_heading(kind)
                        })
                    {
                        text.push_str(raw);
                        diagnostics.push(ParseDiagnostic {
                            byte_offset: pos,
                            message:
                                "複数指定または複雑な範囲内の行中地付きは未対応のため原文を残します"
                                    .into(),
                        });
                    } else {
                        let start = char_len(&text);
                        ranges.push(DecorationRange {
                            start,
                            end: start,
                            kind: DecorationKind::InlineEndAligned,
                            value: Some(em.to_string()),
                            side: None,
                        });
                        inline_end_source = Some((raw, pos));
                    }
                    pos += raw.len();
                    next!();
                }
                if editorial_candidate(note) {
                    apply_editorial_note(note, raw, pos, &mut text, &mut ranges, &mut diagnostics);
                    pos += raw.len();
                    next!();
                }
                if apply_kunten(note, raw, pos, &mut text, &mut ranges, &mut diagnostics) {
                    pos += raw.len();
                    next!();
                }
                if let Some(family) = paired_ruby_start(note) {
                    pos = apply_paired_ruby(
                        input,
                        pos,
                        raw,
                        family,
                        &mut text,
                        &mut ranges,
                        &mut diagnostics,
                    );
                    next!();
                }
                if note == "改行"
                    && stack
                        .iter()
                        .any(|(kind, _, _)| *kind == DecorationKind::Warichu)
                {
                    text.push('\n');
                    pos += raw.len();
                    next!();
                }
                if let Some((target, reading, side)) = target_ruby_note(note) {
                    if let Some(at) = visible_target(&text, &ranges, target) {
                        let range = DecorationRange {
                            start: char_len(&text[..at]),
                            end: char_len(&text[..at]) + char_len(target),
                            kind: DecorationKind::Ruby,
                            value: Some(reading.into()),
                            side: side.map(str::to_string),
                        };
                        if ruby_conflicts(&ranges, &range) {
                            diagnostics.push(ParseDiagnostic {
                                byte_offset: pos,
                                message: "ルビの範囲が重なるため注記を本文に残します".into(),
                            });
                            text.push_str(raw);
                        } else {
                            ranges.push(range);
                        }
                    } else {
                        diagnostics.push(ParseDiagnostic {
                            byte_offset: pos,
                            message: format!("ルビの対象文字列が見つかりません: {target}"),
                        });
                        text.push_str(raw);
                    }
                    pos += raw.len();
                    next!();
                }
                apply_decoration_note(
                    note,
                    raw,
                    pos,
                    &mut text,
                    &mut ranges,
                    &mut diagnostics,
                    &mut stack,
                );
                pos += close + '］'.len_utf8();
                next!();
            }
        }
        let c = rest.chars().next().unwrap();
        text.push(c);
        pos += c.len_utf8();
        if trace {
            record_source_span(
                &mut spans,
                &text[previous_text..],
                input,
                previous_pos,
                pos,
                &mut logical,
            );
        }
    }
    if let Some((raw, at)) = inline_end_source {
        let index = ranges
            .iter()
            .position(|r| r.kind == DecorationKind::InlineEndAligned)
            .unwrap();
        let end = char_len(&text);
        if ranges[index].start == end {
            ranges.remove(index);
            text.push_str(raw);
            if trace {
                record_source_span(&mut spans, raw, input, at, at + raw.len(), &mut logical);
            }
            diagnostics.push(ParseDiagnostic {
                byte_offset: at,
                message: "行中地付きの対象が空のため原文を残します".into(),
            });
        } else {
            ranges[index].end = end;
        }
    }
    if explicit_ruby.is_some() {
        diagnostics.push(ParseDiagnostic {
            byte_offset: input.len(),
            message: "ルビ開始記号に対応するルビ注記がありません".into(),
        });
    }
    for (kind, start, note) in stack {
        if multiline {
            if is_inline_heading(&kind) {
                diagnostics.push(ParseDiagnostic {
                    byte_offset: input.len(),
                    message: "行をまたぐ同行・窓見出しは原稿行ごとに表示します".into(),
                });
            }
            ranges.push(DecorationRange {
                start,
                end: char_len(&text),
                kind: kind.clone(),
                value: annotation_value(&note),
                side: annotation_side(&note),
            });
            active.push((kind, note));
        } else {
            diagnostics.push(ParseDiagnostic {
                byte_offset: input.len(),
                message: format!("終了注記がありません: {}", note),
            });
        }
    }
    if complex_inline_headings(&ranges) {
        diagnostics.push(ParseDiagnostic {
            byte_offset: input.len(),
            message: "同行・窓見出しの重複やルビ・割り注との交差は通常の太字表示に切り替えます"
                .into(),
        });
    }
    if complex_warichu(&ranges, &text.chars().collect::<Vec<_>>()) {
        diagnostics.push(ParseDiagnostic {
            byte_offset: input.len(),
            message: "割り注の入れ子・ルビとの交差は小文字表示に切り替えます".into(),
        });
    }
    (
        ParsedAozoraBlock {
            block: TextBlock { text, ranges },
            diagnostics,
        },
        spans,
    )
}

// Index of the outer closing bracket, including nested gaiji annotations.
pub(crate) fn annotation_end(raw: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (at, ch) in raw.char_indices() {
        match ch {
            '［' => depth += 1,
            '］' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}
