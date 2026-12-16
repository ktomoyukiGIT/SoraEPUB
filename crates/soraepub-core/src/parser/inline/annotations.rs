//! 文字装飾の記法判定と、開始/終了・対象指定の反映。
use super::{
    aozora_number, char_len, crosses_inline_end, heading_level, is_inline_heading, visible_target,
    DecorationKind, DecorationRange, ParseDiagnostic,
};

pub(super) fn target_annotation(note: &str) -> Option<(&str, &str)> {
    let (target, tail) = note.strip_prefix('「')?.split_once('」')?;
    let name = tail
        .strip_prefix('に')
        .or_else(|| tail.strip_prefix('は'))
        .or_else(|| tail.strip_prefix("の左に").map(|_| &tail["の".len()..]))
        .or_else(|| tail.strip_prefix("の右に").map(|_| &tail["の".len()..]))?;
    Some((target, name))
}
pub(super) fn annotation_name(note: &str) -> &str {
    let note = note
        .strip_prefix("ここから")
        .or_else(|| note.strip_prefix("ここで"))
        .unwrap_or(note);
    let note = note
        .strip_suffix("終わり")
        .or_else(|| note.strip_suffix("終り"))
        .unwrap_or(note);
    target_annotation(note).map_or(note, |(_, name)| name)
}
fn decoration_name(note: &str) -> &str {
    let name = annotation_name(note);
    name.strip_prefix("左に")
        .or_else(|| name.strip_prefix("右に"))
        .unwrap_or(name)
}
pub(super) fn annotation_side(note: &str) -> Option<String> {
    annotation_name(note)
        .starts_with("左に")
        .then(|| "left".into())
}
fn emphasis_style(name: &str) -> Option<&'static str> {
    match name {
        "傍点" | "ゴマ傍点" | "圏点" => Some("sesame"),
        "白ゴマ傍点" => Some("open-sesame"),
        "丸傍点" => Some("circle"),
        "白丸傍点" => Some("open-circle"),
        "黒三角傍点" => Some("triangle"),
        "白三角傍点" => Some("open-triangle"),
        "二重丸傍点" => Some("double-circle"),
        "蛇の目傍点" => Some("fisheye"),
        "ばつ傍点" => Some("cross"),
        _ => None,
    }
}
fn underline_style(name: &str) -> Option<&'static str> {
    match name {
        "傍線" | "下線" => Some("solid"),
        "二重傍線" => Some("double"),
        "鎖線" => Some("dotted"),
        "破線" => Some("dashed"),
        "波線" => Some("wavy"),
        _ => None,
    }
}

pub(super) fn inline_heading_name(name: &str) -> Option<(DecorationKind, u8)> {
    inline_heading_options(name).map(|(kind, level, _)| (kind, level))
}
fn inline_heading_options(name: &str) -> Option<(DecorationKind, u8, u8)> {
    let (name, lines) = if let Some((number, rest)) = name.split_once("行取り") {
        let lines = aozora_number(number)?;
        if !matches!(lines, 2 | 3) || !rest.starts_with('窓') {
            return None;
        }
        (rest, lines as u8)
    } else {
        (name, 2)
    };
    let (kind, level) = if let Some(rest) = name.strip_prefix("同行") {
        (DecorationKind::RunInHeading, rest)
    } else {
        (DecorationKind::WindowHeading, name.strip_prefix('窓')?)
    };
    Some((kind, heading_level(level)?, lines))
}
pub(super) fn annotation_kind(name: &str) -> Option<DecorationKind> {
    let name = decoration_name(name);
    if let Some((kind, _)) = inline_heading_name(name) {
        return Some(kind);
    }
    if name.contains('、') {
        return None;
    }
    if name.contains("割り注") {
        return Some(DecorationKind::Warichu);
    }
    if name.contains("行右小書き") {
        return Some(DecorationKind::Superscript);
    }
    if name.contains("行左小書き") {
        return Some(DecorationKind::Subscript);
    }
    if name.contains("大きな文字") || name.contains("小さな文字") {
        if let Some((n, _)) = name.split_once("段階") {
            let n = n.rsplit(['は', 'に']).next().unwrap_or(n);
            if !matches!(font_size_number(n), Some(1..=6)) {
                return None;
            }
        }
        return Some(if name.contains("大きな文字") {
            DecorationKind::Large
        } else {
            DecorationKind::Small
        });
    }
    if name.contains("横組み") {
        return Some(DecorationKind::Horizontal);
    }
    if name.contains("ゴシック") {
        return Some(DecorationKind::Gothic);
    }
    if emphasis_style(name).is_some() {
        Some(DecorationKind::Emphasis)
    } else if underline_style(name).is_some() {
        Some(DecorationKind::Underline)
    } else if name.contains("太字") {
        Some(DecorationKind::Bold)
    } else if name.contains("斜体") {
        Some(DecorationKind::Italic)
    } else if name.contains("縦中横") {
        Some(DecorationKind::TateChuYoko)
    } else if name.contains("上付き") {
        Some(DecorationKind::Superscript)
    } else if name.contains("下付き") {
        Some(DecorationKind::Subscript)
    } else if name.contains("囲み") || name.contains("罫囲み") {
        Some(DecorationKind::Frame)
    } else {
        None
    }
}

// 文字サイズに限って漢数字の一〜六を受理する。他の数値構文を広げない。
fn font_size_number(value: &str) -> Option<u16> {
    match value {
        "一" => Some(1),
        "二" => Some(2),
        "三" => Some(3),
        "四" => Some(4),
        "五" => Some(5),
        "六" => Some(6),
        _ => aozora_number(value),
    }
}

pub(super) fn annotation_value(note: &str) -> Option<String> {
    let name = decoration_name(note);
    if let Some((_, level, lines)) = inline_heading_options(name) {
        return Some(if lines == 3 {
            format!("{level}:3")
        } else {
            level.to_string()
        });
    }
    if let Some(style) = emphasis_style(name) {
        return (style != "sesame").then(|| style.into());
    }
    if let Some(style) = underline_style(name) {
        return (style != "solid").then(|| style.into());
    }
    let prefix = note.split_once("段階")?.0.trim_start_matches("ここから");
    let prefix = prefix.rsplit(['は', 'に']).next().unwrap_or(prefix);
    font_size_number(prefix).map(|n| n.to_string())
}

// 装飾の範囲と原文を更新する。走査位置・原稿位置対応の記録は呼出し側で行う。
pub(super) fn apply_decoration_note(
    note: &str,
    raw: &str,
    pos: usize,
    text: &mut String,
    ranges: &mut Vec<DecorationRange>,
    diagnostics: &mut Vec<ParseDiagnostic>,
    stack: &mut Vec<(DecorationKind, usize, String)>,
) {
    let end_note = note.ends_with("終わり") || note.ends_with("終り");
    let start_note = note.starts_with("ここから")
        || inline_heading_name(note).is_some()
        || (!end_note
            && !note.starts_with('「')
            && matches!(
                annotation_kind(note),
                Some(DecorationKind::Emphasis | DecorationKind::Underline)
            ))
        || matches!(
            note,
            "太字"
                | "斜体"
                | "ゴシック"
                | "大きな文字"
                | "小さな文字"
                | "罫囲み"
                | "縦中横"
                | "横組み"
                | "割り注"
                | "行右小書き"
                | "行左小書き"
                | "上付き小文字"
                | "下付き小文字"
        )
        || (!end_note
            && !note.starts_with('「')
            && (note.contains("段階大きな文字") || note.contains("段階小さな文字")));
    let kind_name = annotation_name(note);
    if let Some(kind) = annotation_kind(kind_name) {
        if start_note {
            stack.push((kind, char_len(text), note.to_string()));
        } else if end_note {
            if let Some(index) = stack.iter().rposition(|(open, _, open_note)| {
                *open == kind
                    && (!matches!(
                        kind,
                        DecorationKind::Emphasis
                            | DecorationKind::Underline
                            | DecorationKind::RunInHeading
                            | DecorationKind::WindowHeading
                    ) || (annotation_value(open_note) == annotation_value(note)
                        && annotation_side(open_note) == annotation_side(note)))
            }) {
                let (open, start, open_note) = stack.remove(index);
                ranges.push(DecorationRange {
                    start,
                    end: char_len(text),
                    kind: open,
                    value: annotation_value(&open_note),
                    side: annotation_side(&open_note),
                });
            } else {
                diagnostics.push(ParseDiagnostic {
                    byte_offset: pos,
                    message: format!("対応する開始注記がありません: {}", note),
                });
                text.push_str(raw);
            }
        } else if let Some((target, _)) = target_annotation(note) {
            {
                // Search the most recent occurrence in the accumulated visible text.
                if let Some(at) = visible_target(text, ranges, target) {
                    let start = char_len(&text[..at]);
                    let end = start + char_len(target);
                    if (kind == DecorationKind::Warichu || is_inline_heading(&kind))
                        && crosses_inline_end(ranges, start, end)
                    {
                        diagnostics.push(ParseDiagnostic {
                            byte_offset: pos,
                            message: "行中地付きの境界をまたぐ指定のため原文を残します".into(),
                        });
                        text.push_str(raw);
                    } else {
                        ranges.push(DecorationRange {
                            start,
                            end,
                            kind,
                            value: annotation_value(note),
                            side: annotation_side(note),
                        });
                    }
                } else {
                    diagnostics.push(ParseDiagnostic {
                        byte_offset: pos,
                        message: format!("対象文字列が見つかりません: {}", target),
                    });
                    text.push_str(raw);
                }
            }
        } else {
            diagnostics.push(ParseDiagnostic {
                byte_offset: pos,
                message: format!("未対応の注記形式: {}", note),
            });
            text.push_str(raw);
        }
    } else {
        diagnostics.push(ParseDiagnostic {
            byte_offset: pos,
            message: format!("未対応の注記: {}", note),
        });
        text.push_str(raw);
    }
}
