//! 段落配置の注記と、ページ境界での配置範囲の終了。
use super::{
    aozora_number, section_note, source_parts, Block, ParseDiagnostic, StructuredBlock,
    TextAlignment,
};

#[derive(Clone, Copy)]
pub(super) enum Layout {
    Align(TextAlignment),
    Compound(u16, u16, u16, Option<u16>),
    Measure(u16),
    Boxed,
    Horizontal,
    Ground(Option<u16>),
    PageCenter,
    Indent(u16),
    End(u16),
    Hanging(u16, u16),
}
impl Layout {
    pub(super) fn is_indent_run(self) -> bool {
        matches!(
            self,
            Self::Indent(_) | Self::Hanging(_, _) | Self::Compound(_, _, _, _)
        )
    }

    pub(super) fn wrap(self, blocks: Vec<Block>) -> Block {
        match self {
            Self::Compound(first_em, rest_em, end_em, measure_em) => {
                StructuredBlock::ParagraphLayout {
                    first_em,
                    rest_em,
                    end_em,
                    measure_em,
                    blocks,
                }
            }
            Self::Align(alignment) => StructuredBlock::TextAligned { alignment, blocks },
            Self::Measure(em) => StructuredBlock::LineMeasure { em, blocks },
            Self::Boxed => StructuredBlock::Boxed { blocks },
            Self::Horizontal => StructuredBlock::Horizontal { blocks },
            Self::Ground(measure_em) => StructuredBlock::GroundAligned { measure_em, blocks },
            Self::PageCenter => StructuredBlock::PageCentered { blocks },
            Self::Indent(em) => StructuredBlock::Indent { em, blocks },
            Self::End(em) => StructuredBlock::EndAligned { em, blocks },
            Self::Hanging(first_em, rest_em) => StructuredBlock::HangingIndent {
                first_em,
                rest_em,
                blocks,
            },
        }
        .into()
    }
    pub(super) fn closes(self, name: &str) -> bool {
        match self {
            Self::Compound(_, _, _, _) => matches!(name, "字下げ" | "配置"),
            Self::Align(alignment) => name == alignment.name(),
            Self::Measure(_) => name == "字詰め",
            Self::Boxed => name == "罫囲み",
            Self::Horizontal => name == "横組み",
            Self::Ground(_) => name == "地付き揃え",
            Self::PageCenter => false,
            Self::End(_) => matches!(name, "地付き" | "字上げ"),
            _ => name == "字下げ",
        }
    }
}
// A page-level container ends at a page boundary, not at an invented end annotation.
pub(super) fn close_page_center(
    blocks: &mut Vec<Block>,
    stack: &mut Vec<(Layout, usize, Vec<Block>)>,
    diagnostics: &mut Vec<ParseDiagnostic>,
) {
    if !stack
        .iter()
        .any(|(kind, _, _)| matches!(kind, Layout::PageCenter))
    {
        return;
    }
    while let Some((kind, start, mut parent)) = stack.pop() {
        let is_center = matches!(kind, Layout::PageCenter);
        if !is_center {
            diagnostics.push(ParseDiagnostic {
                byte_offset: start,
                message: "左右中央のページ境界前に配置注記の終了がありません".into(),
            });
        }
        parent.push(kind.wrap(std::mem::take(blocks)));
        *blocks = parent;
        if is_center {
            break;
        }
    }
}

fn compound_layout(name: &str) -> Option<Layout> {
    let mut first = None;
    let mut rest = None;
    let mut end = None;
    let mut measure = None;
    for item in name.split('、').map(str::trim) {
        if let Some(n) = item
            .strip_prefix("折り返して")
            .and_then(|s| s.strip_suffix("字下げ"))
            .and_then(aozora_number)
        {
            if rest.replace(n).is_some() {
                return None;
            }
        } else if item == "改行天付き" {
            if first.replace(0).is_some() {
                return None;
            }
        } else if let Some(n) = item.strip_suffix("字下げ").and_then(aozora_number) {
            if first.replace(n).is_some() {
                return None;
            }
        } else if let Some(n) = item
            .strip_prefix("地から")
            .and_then(|s| s.strip_suffix("字上げ"))
            .and_then(aozora_number)
        {
            if end.replace(n).is_some() {
                return None;
            }
        } else {
            let n = item
                .strip_suffix("字詰め")
                .and_then(aozora_number)
                .filter(|n| *n > 0)?;
            if measure.replace(n).is_some() {
                return None;
            }
        }
    }
    let first = first.unwrap_or(0);
    let rest = rest.unwrap_or(first);
    Some(Layout::Compound(first, rest, end.unwrap_or(0), measure))
}

pub(super) fn layout_note(name: &str) -> Option<Layout> {
    if name.contains('、') {
        let items: Vec<_> = name.split('、').map(str::trim).collect();
        if items.contains(&"地付き揃え") {
            if items.len() != 2 {
                return None;
            }
            let other = if items[0] == "地付き揃え" {
                items[1]
            } else {
                items[0]
            };
            return other
                .strip_suffix("字詰め")
                .and_then(aozora_number)
                .filter(|n| *n > 0)
                .map(|n| Layout::Ground(Some(n)));
        }
        // 従来の二項目の凸凹字下げは既存のBook形を維持する。
        if let [first, rest] = items.as_slice() {
            let first = if *first == "改行天付き" {
                Some(0)
            } else {
                first.strip_suffix("字下げ").and_then(aozora_number)
            };
            let rest = rest
                .strip_prefix("折り返して")
                .and_then(|s| s.strip_suffix("字下げ"))
                .and_then(aozora_number);
            if let (Some(first), Some(rest)) = (first, rest) {
                return Some(Layout::Hanging(first, rest));
            }
        }
        return compound_layout(name);
    }
    match name {
        "左揃え" => return Some(Layout::Align(TextAlignment::Start)),
        "右揃え" => return Some(Layout::Align(TextAlignment::End)),
        "中央揃え" => return Some(Layout::Align(TextAlignment::Center)),
        "両端揃え" => return Some(Layout::Align(TextAlignment::Justify)),
        "罫囲み" => return Some(Layout::Boxed),
        "横組み" => return Some(Layout::Horizontal),
        _ => {}
    }
    if let Some(n) = name
        .strip_suffix("字詰め")
        .and_then(aozora_number)
        .filter(|n| *n > 0)
    {
        return Some(Layout::Measure(n));
    }
    if name == "地付き揃え" {
        return Some(Layout::Ground(None));
    }
    if name == "地付き" {
        return Some(Layout::End(0));
    }
    if let Some(n) = name
        .strip_prefix("地から")
        .and_then(|s| s.strip_suffix("字上げ"))
        .and_then(aozora_number)
    {
        return Some(Layout::End(n));
    }
    name.strip_suffix("字下げ")
        .and_then(|s| aozora_number(s.strip_prefix("天から").unwrap_or(s)))
        .map(Layout::Indent)
}

pub(super) fn leading_line_layout(line: &str) -> Option<(Layout, &str)> {
    let (name, rest) = line.strip_prefix("［＃")?.split_once('］')?;
    layout_note(name)
        .filter(|kind| {
            matches!(
                kind,
                Layout::Align(_)
                    | Layout::Compound(_, _, _, _)
                    | Layout::Indent(_)
                    | Layout::End(_)
                    | Layout::Ground(_)
                    | Layout::Hanging(_, _)
                    | Layout::Measure(_)
            )
        })
        .map(|kind| (kind, rest))
}

// Preserve fully paired legacy nesting. Starts left unmatched by ordinary pairing
// may end implicitly when the next compatible indentation block begins.
pub(super) fn explicitly_paired_layout_starts(
    source: &str,
    excluded: &[(usize, usize)],
) -> std::collections::HashSet<usize> {
    let mut paired = std::collections::HashSet::new();
    let mut stack: Vec<(Layout, usize)> = Vec::new();
    let mut offset = 0;
    for (segment, _) in source_parts(source) {
        if excluded
            .iter()
            .any(|&(start, end)| start <= offset && offset < end)
        {
            offset += segment.len();
            continue;
        }
        let line = segment.trim_end_matches(['\r', '\n', '\u{c}']);
        let page_boundary = matches!(
            line,
            "［＃ページの左右中央］" | "［＃改ページ］" | "［＃改丁］" | "［＃改見開き］"
        );
        if page_boundary {
            if let Some(index) = stack
                .iter()
                .position(|(kind, _)| matches!(kind, Layout::PageCenter))
            {
                stack.truncate(index);
            }
        }
        if section_note(line).is_some() {
            stack.clear();
        } else if line == "［＃ページの左右中央］" {
            if stack.is_empty() {
                stack.push((Layout::PageCenter, offset));
            }
        } else if let Some(kind) = line
            .strip_prefix("［＃ここから")
            .and_then(|s| s.strip_suffix('］'))
            .and_then(layout_note)
        {
            stack.push((kind, offset));
        } else if let Some(end) = line
            .strip_prefix("［＃ここで")
            .and_then(|s| s.strip_suffix("終わり］"))
        {
            if let Some(index) = stack.iter().rposition(|(kind, _)| kind.closes(end)) {
                // An enclosing box/measure ends a run too: don't let an omitted
                // indent ending consume an outer block's later ending instead.
                if stack[index + 1..]
                    .iter()
                    .all(|(kind, _)| kind.is_indent_run())
                {
                    stack.truncate(index + 1);
                    paired.insert(stack.pop().unwrap().1);
                }
            }
        }
        if segment.ends_with('\u{c}') {
            if let Some(index) = stack
                .iter()
                .position(|(kind, _)| matches!(kind, Layout::PageCenter))
            {
                stack.truncate(index);
            }
        }
        offset += segment.len();
    }
    paired
}
