//! 訓点の受理範囲と、直前の親文字・範囲との対応。
use super::{
    char_len, is_kanji, kana_mark, ruby_script, DecorationKind, DecorationRange, ParseDiagnostic,
};

pub(crate) fn is_kunten(kind: &DecorationKind) -> bool {
    matches!(kind, DecorationKind::Kaeriten | DecorationKind::Okurigana)
}

// Anchors belong to the preceding fragment, including its trailing boundary.
pub(crate) fn range_intersects(range: &DecorationRange, start: usize, end: usize) -> bool {
    if is_kunten(&range.kind) {
        start < range.start && range.start <= end
    } else {
        range.start < end && range.end > start
    }
}

pub(crate) fn valid_kunten_value(kind: &DecorationKind, value: &str) -> bool {
    match kind {
        DecorationKind::Kaeriten => matches!(
            value,
            "レ" | "一"
                | "二"
                | "三"
                | "四"
                | "上"
                | "中"
                | "下"
                | "甲"
                | "乙"
                | "丙"
                | "丁"
                | "天"
                | "地"
                | "人"
                | "一レ"
                | "上レ"
        ),
        DecorationKind::Okurigana => {
            !value.is_empty()
                && value
                    .chars()
                    .all(|c| is_kanji(c) || matches!(ruby_script(c), 2 | 3) || kana_mark(c))
                && value
                    .chars()
                    .any(|c| is_kanji(c) || matches!(ruby_script(c), 2 | 3))
        }
        _ => false,
    }
}

pub(super) fn kunten_note(note: &str) -> Option<(DecorationKind, &str)> {
    if valid_kunten_value(&DecorationKind::Kaeriten, note) {
        Some((DecorationKind::Kaeriten, note))
    } else {
        let value = note.strip_prefix('（')?.strip_suffix('）')?;
        valid_kunten_value(&DecorationKind::Okurigana, value)
            .then_some((DecorationKind::Okurigana, value))
    }
}

pub(crate) fn kunten_parent(text: &str, ranges: &[DecorationRange], anchor: usize) -> bool {
    let mut before = text.chars().take(anchor).collect::<Vec<_>>();
    let Some(last) = before.pop() else {
        return false;
    };
    is_kanji(last)
        || (last == '‐' && before.last().is_some_and(|c| is_kanji(*c)))
        || (last == '※'
            && ranges
                .iter()
                .any(|r| matches!(r.kind, DecorationKind::GaijiImage { .. }) && r.end == anchor))
}

// 訓点に該当した場合、親文字・重複・指定順を検証して反映する。
// 走査と原稿位置対応の記録は呼出し側で行う。
pub(super) fn apply_kunten(
    note: &str,
    raw: &str,
    pos: usize,
    text: &mut String,
    ranges: &mut Vec<DecorationRange>,
    diagnostics: &mut Vec<ParseDiagnostic>,
) -> bool {
    if let Some((kind, value)) = kunten_note(note) {
        let anchor = char_len(text);
        let marks: Vec<_> = ranges
            .iter()
            .filter(|r| is_kunten(&r.kind) && r.start == anchor)
            .collect();
        let valid = kunten_parent(text, ranges, anchor)
            && !marks.iter().any(|r| r.kind == kind)
            && !(kind == DecorationKind::Okurigana && !marks.is_empty());
        if valid {
            ranges.push(DecorationRange {
                start: anchor,
                end: anchor,
                kind,
                value: Some(value.into()),
                side: None,
            });
        } else {
            text.push_str(raw);
            diagnostics.push(ParseDiagnostic {
                byte_offset: pos,
                message: "訓点の親文字・重複または指定順が不正なため原文を残します".into(),
            });
        }
        return true;
    }
    false
}
