//! 明示した行内書式の範囲。原稿行を保持し、内部画像や構造注記を先行抽出しない。
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Caption,
    UnorderedList,
    OrderedList,
    Table,
    HeaderTable,
}
impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Caption => "複数行キャプション",
            Self::UnorderedList => "箇条書き",
            Self::OrderedList => "番号付きリスト",
            Self::Table | Self::HeaderTable => "表",
        }
    }
}
pub(super) fn opening(line: &str) -> Option<Kind> {
    match line {
        "［＃ここから表］" => Some(Kind::Table),
        "［＃ここから表、先頭行は見出し］" => Some(Kind::HeaderTable),
        "［＃ここからキャプション］" => Some(Kind::Caption),
        "［＃ここから箇条書き］" => Some(Kind::UnorderedList),
        "［＃ここから番号付きリスト］" => Some(Kind::OrderedList),
        _ => None,
    }
}
fn closing(line: &str) -> Option<Kind> {
    match line {
        "［＃ここで表終わり］" => Some(Kind::Table),
        "［＃ここでキャプション終わり］" => Some(Kind::Caption),
        "［＃ここで箇条書き終わり］" => Some(Kind::UnorderedList),
        "［＃ここで番号付きリスト終わり］" => Some(Kind::OrderedList),
        _ => None,
    }
}
pub(super) struct InlineScope {
    pub end: usize,
    pub blocks: Vec<Block>,
    pub diagnostics: Vec<ParseDiagnostic>,
    pub lines: Vec<usize>,
    pub locations: Vec<Vec<InlineSourceSpan>>,
}
fn boundary(line: &str) -> bool {
    matches!(
        line,
        "［＃改ページ］"
            | "［＃改丁］"
            | "［＃改見開き］"
            | "［＃ページの左右中央］"
            | "［＃本文終わり］"
    ) || line.contains('\u{c}')
        || section_note(line).is_some()
        || line.starts_with("［＃ここから脚注：")
        || line.starts_with("［＃ここから文末注：")
        || line.starts_with("［＃ここで脚注終わり")
        || line.starts_with("［＃ここで文末注終わり")
        || line
            .strip_prefix("［＃ここから")
            .and_then(|s| s.strip_suffix('］'))
            .is_some_and(|s| layout_note(s).is_some() || heading_level(s).is_some())
        || line
            .strip_prefix("［＃ここで")
            .and_then(|s| s.strip_suffix("終わり］"))
            .is_some_and(|s| {
                heading_level(s).is_some()
                    || matches!(
                        s,
                        "字下げ"
                            | "配置"
                            | "字詰め"
                            | "罫囲み"
                            | "横組み"
                            | "地付き揃え"
                            | "地付き"
                            | "字上げ"
                            | "左揃え"
                            | "右揃え"
                            | "中央揃え"
                            | "両端揃え"
                    )
            })
}

fn literal(line: &str, offset: usize, trace: bool) -> (TextBlock, Vec<InlineSourceSpan>) {
    (
        TextBlock {
            text: line.into(),
            ranges: vec![],
        },
        if trace {
            vec![InlineSourceSpan {
                start: 0,
                end: line.encode_utf16().count(),
                byte_start: offset,
                byte_end: offset + line.len(),
                literal: true,
            }]
        } else {
            vec![]
        },
    )
}

pub(super) fn parse(
    source: &str,
    start: usize,
    first_line: usize,
    inherited: &[(DecorationKind, String)],
    allowed: bool,
    trace: bool,
    kind: Kind,
) -> InlineScope {
    let table = matches!(kind, Kind::Table | Kind::HeaderTable);
    let mut rows = Vec::new();
    let mut end = start;
    let mut depth = 0;
    let mut nested = false;
    let mut closed = false;
    for (i, row) in source[start..].split_inclusive(['\n', '\u{c}']).enumerate() {
        let line = row.trim_end_matches(['\r', '\n', '\u{c}']);
        if i > 0 && boundary(line) {
            break;
        }
        rows.push((end, first_line + i, line));
        end += row.len();
        if opening(line).is_some() {
            depth += 1;
            nested |= depth > 1;
        }
        if let Some(ending) = closing(line) {
            depth -= 1;
            if depth == 0 {
                closed = ending == kind || ending == Kind::Table && kind == Kind::HeaderTable;
                break;
            }
        }
        if row.ends_with('\u{c}') {
            break;
        }
    }
    let valid = allowed
        && closed
        && !nested
        && rows[1..rows.len().saturating_sub(1)]
            .iter()
            .any(|(_, _, s)| !s.trim().is_empty());
    let mut result = InlineScope {
        end,
        blocks: Vec::new(),
        diagnostics: Vec::new(),
        lines: Vec::new(),
        locations: Vec::new(),
    };
    if !valid {
        result.diagnostics.push(ParseDiagnostic {
            byte_offset: start,
            message: format!("不正または未終了の{}のため原文を残します", kind.name()),
        });
    }
    let mut active = inherited.to_vec();
    let selected = if valid {
        &rows[1..rows.len() - 1]
    } else {
        &rows[..]
    };
    for &(offset, line_index, line) in selected {
        for (at, c) in line.char_indices().filter(|(_, c)| !xml_char(*c)) {
            result.diagnostics.push(ParseDiagnostic {
                byte_offset: offset + at,
                message: format!("XMLで使用できない制御文字 U+{:04X} を置換します", c as u32),
            });
        }
        if valid && table {
            let mut cells = Vec::new();
            let mut cell_offset = offset;
            for cell in line.split('\t') {
                let mut state = inherited.to_vec();
                let (mut parsed, mut spans) = parse_inline_traced(cell, &mut state, true, trace);
                notes::shift_refs(&mut parsed.block, cell_offset);
                if trace && cell.is_empty() {
                    spans.push(InlineSourceSpan {
                        start: 0,
                        end: 0,
                        byte_start: 0,
                        byte_end: 0,
                        literal: true,
                    });
                }
                for span in &mut spans {
                    span.byte_start += cell_offset;
                    span.byte_end += cell_offset;
                }
                result
                    .diagnostics
                    .extend(parsed.diagnostics.into_iter().map(|mut d| {
                        d.byte_offset += cell_offset;
                        d
                    }));
                if state != inherited {
                    result.diagnostics.push(ParseDiagnostic {
                        byte_offset: cell_offset,
                        message: "表のセル内で文字装飾の開始・終了が対応していません".into(),
                    });
                }
                cells.push(parsed.block.into());
                result.lines.push(line_index);
                if trace {
                    result.locations.push(spans);
                }
                cell_offset += cell.len() + 1;
            }
            result
                .blocks
                .push(StructuredBlock::TableRow { blocks: cells }.into());
            continue;
        }
        let (content, spans) = if valid {
            let (mut parsed, mut spans) = parse_inline_traced(line, &mut active, true, trace);
            notes::shift_refs(&mut parsed.block, offset);
            for span in &mut spans {
                span.byte_start += offset;
                span.byte_end += offset;
            }
            result
                .diagnostics
                .extend(parsed.diagnostics.into_iter().map(|mut d| {
                    d.byte_offset += offset;
                    d
                }));
            (parsed.block, spans)
        } else {
            literal(line, offset, trace)
        };
        result.blocks.push(if valid && kind == Kind::Caption {
            StructuredBlock::Caption { content }.into()
        } else {
            content.into()
        });
        result.lines.push(line_index);
        if trace {
            result.locations.push(spans);
        }
    }
    if valid
        && !table
        && kind != Kind::Caption
        && !result
            .blocks
            .iter()
            .any(|b| matches!(b,Block::Paragraph(p) if !p.text.trim().is_empty()))
    {
        result.blocks.clear();
        result.lines.clear();
        result.locations.clear();
        result.diagnostics.push(ParseDiagnostic {
            byte_offset: start,
            message: "空のリストのため原文を残します".into(),
        });
        for &(offset, line_index, line) in &rows {
            let (content, spans) = literal(line, offset, trace);
            result.blocks.push(content.into());
            result.lines.push(line_index);
            if trace {
                result.locations.push(spans);
            }
        }
        return result;
    }
    if valid
        && table
        && crate::render::validate_table(kind == Kind::HeaderTable, &result.blocks).is_err()
    {
        result.blocks.clear();
        result.lines.clear();
        result.locations.clear();
        result.diagnostics.push(ParseDiagnostic {
            byte_offset: start,
            message: "列数・見出し行・本文、またはセル内の改行が不正な表のため原文を残します"
                .into(),
        });
        for &(offset, line_index, line) in &rows {
            let (content, spans) = literal(line, offset, trace);
            result.blocks.push(content.into());
            result.lines.push(line_index);
            if trace {
                result.locations.push(spans);
            }
        }
        return result;
    }
    if valid {
        if active != inherited {
            result.diagnostics.push(ParseDiagnostic {
                byte_offset: end,
                message: format!(
                    "{}の境界で文字装飾の開始・終了が対応していません",
                    kind.name()
                ),
            });
        }
        result.blocks = vec![match kind {
            Kind::Table | Kind::HeaderTable => StructuredBlock::Table {
                header_row: kind == Kind::HeaderTable,
                blocks: result.blocks,
            },
            Kind::Caption => StructuredBlock::CaptionGroup {
                blocks: result.blocks,
            },
            Kind::UnorderedList | Kind::OrderedList => StructuredBlock::List {
                ordered: kind == Kind::OrderedList,
                blocks: result.blocks,
            },
        }
        .into()];
    }
    result
}
