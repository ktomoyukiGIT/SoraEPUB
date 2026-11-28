//! 明示したリンクと注参照の行内範囲。元注記と原稿バイト位置を保持する。
use super::{char_len, notes, DecorationKind, DecorationRange};

// 解決前の参照を記録する。参照先や注番号の確定は既存の後段処理が担当する。
pub(super) fn apply_reference(
    note: &str,
    raw: &str,
    pos: usize,
    text: &mut String,
    ranges: &mut Vec<DecorationRange>,
) -> bool {
    if let Some((external, target, label)) = crate::links::notation(note) {
        let start = char_len(text);
        text.push_str(raw);
        ranges.push(DecorationRange {
            start,
            end: char_len(text),
            kind: DecorationKind::Link {
                target: target.into(),
                label: label.into(),
                external,
                chapter: None,
                source_byte_offset: pos,
            },
            value: None,
            side: None,
        });
        return true;
    }
    if let Some(id) = note
        .strip_prefix("注参照：")
        .filter(|id| notes::valid_id(id))
    {
        let start = char_len(text);
        text.push_str(raw);
        ranges.push(DecorationRange {
            start,
            end: char_len(text),
            kind: DecorationKind::NoteReference {
                id: id.into(),
                number: 0,
                chapter: 0,
                reference: 0,
                source_byte_offset: pos,
            },
            value: None,
            side: None,
        });
        return true;
    }
    false
}
