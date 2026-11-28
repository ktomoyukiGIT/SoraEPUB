//! 訂正・ママ注記の受理と、対象を確認した原文の保持。
use super::{char_len, visible_target, xml_char, DecorationKind, DecorationRange, ParseDiagnostic};

pub(super) fn editorial_candidate(note: &str) -> bool {
    note.starts_with("ルビの")
        || note.strip_prefix('「').is_some_and(|s| {
            s.split_once('」').is_some_and(|(_, tail)| {
                tail.starts_with("は底本では") || tail.starts_with("はママ")
            }) || (!s.contains('」') && s.contains("は底本では"))
        })
}

fn plain_note_quote(value: &str) -> bool {
    !value.is_empty()
        && !value.contains(['「', '」', '［', '］', '\r', '\n'])
        && value.chars().all(xml_char)
}

fn editorial_note(note: &str) -> Option<(&str, bool)> {
    let (rest, reading) = note
        .strip_prefix("ルビの")
        .map_or((note, false), |s| (s, true));
    let (target, tail) = rest.strip_prefix('「')?.split_once('」')?;
    if !plain_note_quote(target) {
        return None;
    }
    if tail != "はママ" {
        let original = tail.strip_prefix("は底本では「")?.strip_suffix('」')?;
        if !plain_note_quote(original) {
            return None;
        }
    }
    Some((target, reading))
}

// 原文を残したまま、受理できる注記の装飾または不正指定の診断を反映する。
pub(super) fn apply_editorial_note(
    note: &str,
    raw: &str,
    pos: usize,
    text: &mut String,
    ranges: &mut Vec<DecorationRange>,
    diagnostics: &mut Vec<ParseDiagnostic>,
) {
    let valid = editorial_note(note).is_some_and(|(target, reading)| {
        if reading {
            ranges
                .iter()
                .any(|r| r.kind == DecorationKind::Ruby && r.value.as_deref() == Some(target))
        } else {
            visible_target(text, ranges, target).is_some()
        }
    });
    let start = char_len(text);
    text.push_str(raw);
    if valid {
        ranges.push(DecorationRange {
            start,
            end: char_len(text),
            kind: DecorationKind::EditorialNote,
            value: None,
            side: None,
        });
    } else {
        diagnostics.push(ParseDiagnostic {
            byte_offset: pos,
            message: "訂正・ママ注記の書式または対象が不正なため原文を残します".into(),
        });
    }
}
