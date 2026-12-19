//! ルビの範囲判定・文字種と、開始/終了型の検証・反映。
use super::{
    annotation_end, char_len, crosses_inline_end, is_kunten, parse_aozora_line, DecorationKind,
    DecorationRange, ParseDiagnostic,
};

pub(super) fn paired_ruby_start(note: &str) -> Option<&str> {
    match note {
        "左にルビ付き" | "左に注記付き" | "注記付き" => Some(note),
        _ => None,
    }
}

pub(super) fn paired_ruby_end(note: &str) -> Option<(&'static str, &str, Option<&'static str>)> {
    let (rest, left) = if let Some(rest) = note.strip_prefix("左に") {
        (rest, true)
    } else {
        (note, false)
    };
    let rest = rest.strip_prefix('「')?;
    if left {
        if let Some(reading) = rest.strip_suffix("」のルビ付き終わり") {
            return Some(("左にルビ付き", reading, Some("left")));
        }
    }
    let reading = rest.strip_suffix("」の注記付き終わり")?;
    Some((
        if left {
            "左に注記付き"
        } else {
            "注記付き"
        },
        reading,
        left.then_some("left"),
    ))
}

pub(super) fn ruby_conflicts(ranges: &[DecorationRange], candidate: &DecorationRange) -> bool {
    if crosses_inline_end(ranges, candidate.start, candidate.end) {
        return true;
    }
    if ranges.iter().any(|r| {
        r.kind == DecorationKind::EditorialNote
            && r.start < candidate.end
            && candidate.start < r.end
    }) {
        return true;
    }
    if ranges
        .iter()
        .any(|r| is_kunten(&r.kind) && candidate.start < r.start && r.start < candidate.end)
    {
        return true;
    }
    ranges
        .iter()
        .filter(|r| {
            r.kind == DecorationKind::Ruby && r.start < candidate.end && candidate.start < r.end
        })
        .any(|r| {
            r.start != candidate.start
                || r.end != candidate.end
                || (r.side.as_deref() == Some("left"))
                    == (candidate.side.as_deref() == Some("left"))
        })
}
pub(super) fn target_ruby_note(note: &str) -> Option<(&str, &str, Option<&'static str>)> {
    let (target, rest) = note.strip_prefix('「')?.split_once('」')?;
    let (rest, side) = if let Some(rest) = rest.strip_prefix("の左に「") {
        (rest, Some("left"))
    } else if let Some(rest) = rest.strip_prefix("の右に「") {
        (rest, None)
    } else {
        (rest.strip_prefix("に「")?, None)
    };
    let reading = rest
        .strip_suffix("」のルビ")
        .or_else(|| rest.strip_suffix("」の注記"))?;
    Some((target, reading, side))
}
pub(super) fn kana_mark(c: char) -> bool {
    matches!(c, 'ー' | '\u{3099}'..='\u{309c}')
}
pub(super) fn ruby_script(c: char) -> u8 {
    if is_kanji(c) {
        1
    } else if matches!(c, '\u{3041}'..='\u{3096}' | 'ゝ' | 'ゞ' | 'ゟ') {
        2
    } else if matches!(c,'\u{30a1}'..='\u{30fa}'|'ヽ'|'ヾ'|'ヿ'|'\u{31f0}'..='\u{31ff}'|'\u{ff66}'..='\u{ff9f}')
    {
        3
    } else if c.is_ascii_alphabetic()
        || (matches!(c,'\u{00c0}'..='\u{024f}'|'Ａ'..='Ｚ'|'ａ'..='ｚ') && c.is_alphabetic())
    {
        4
    } else if matches!(c, '\u{0370}'..='\u{03ff}' | '\u{1f00}'..='\u{1fff}') && c.is_alphabetic() {
        5
    } else if matches!(c, '\u{05d0}'..='\u{05ea}') {
        6
    } else if c.is_ascii_digit() || matches!(c, '０'..='９') {
        7
    } else if matches!(
        c,
        '?' | '？' | '!' | '！' | '+' | '＋' | '\u{2135}'..='\u{2138}'
    ) {
        8
    } else {
        0
    }
}

pub(super) fn has_ruby_notation(mut rest: &str) -> bool {
    while let Some(at) = rest.find('《') {
        rest = &rest[at..];
        if let Some(literal) = rest.strip_prefix("《《") {
            if let Some(end) = literal.find("》》") {
                rest = &literal[end + "》》".len()..];
                continue;
            }
        }
        return rest.contains('》');
    }
    false
}

pub(super) fn is_kanji(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '々' | '〆' | 'ヶ' | '〇' | '\u{20000}'..='\u{2fa1f}' | '\u{30000}'..='\u{323af}')
}

// 親文字の判定だけを担当する。明示ルビの開始位置の消費は呼出し側で保持する。
pub(super) fn implicit_ruby_start(text: &str, ranges: &[DecorationRange]) -> Option<usize> {
    // Aozora implicit ruby defaults to the immediately preceding kanji run.
    let chars: Vec<char> = text.chars().collect();
    let mut index = chars.len();
    // 漢字に直結したVSだけを親文字に含める。孤立VSや他文字のVSは拾わない。
    let kanji_variation = |i: usize| {
        i > 0
            && is_kanji(chars[i - 1])
            && matches!(chars[i], '\u{fe00}'..='\u{fe0f}' | '\u{e0100}'..='\u{e01ef}')
    };
    let script = chars
        .iter()
        .enumerate()
        .rev()
        .find(|(i, c)| !kana_mark(**c) && !kanji_variation(*i))
        .map_or(0, |(_, c)| ruby_script(*c));
    // 記号は直前の1字のみ。他の記号や句読点へ範囲を広げない。
    if script == 8 {
        index -= 1;
    }
    while index > 0
        && script != 0
        && script != 8
        && (ruby_script(chars[index - 1]) == script
            || (script == 1 && kanji_variation(index - 1))
            || ((script == 2 || script == 3) && kana_mark(chars[index - 1])))
    {
        index -= 1;
    }
    // A preceding ruby ends the implicit base, even within one script run.
    for previous in ranges {
        if (previous.kind == DecorationKind::Ruby
            || is_kunten(&previous.kind)
            || previous.kind == DecorationKind::InlineEndAligned)
            && previous.end < chars.len()
        {
            index = index.max(previous.end);
        }
    }
    if index < chars.len() {
        Some(index)
    } else {
        None
    }
}

// 開始/終了を一括検証して本文・装飾・診断を更新し、次の原稿位置を返す。
// 呼出し側の走査ループが、元の範囲単位で原稿位置の対応を記録する。
pub(super) fn apply_paired_ruby(
    input: &str,
    mut pos: usize,
    raw: &str,
    family: &str,
    text: &mut String,
    ranges: &mut Vec<DecorationRange>,
    diagnostics: &mut Vec<ParseDiagnostic>,
) -> usize {
    // Resolve a complete line-local pair transactionally. Failed pairs
    // retain both markers and their original body, without shifting
    // the source offsets of any following diagnostics.
    let body_start = pos + raw.len();
    let mut cursor = body_start;
    let mut depth = 1;
    let mut pair = None;
    let mut nested = false;
    while let Some(at) = input[cursor..].find("［＃") {
        if let Some(literal) = input[cursor..].find("《《").filter(|l| *l < at) {
            let literal = cursor + literal + "《《".len();
            if let Some(end) = input[literal..].find("》》") {
                cursor = literal + end + "》》".len();
                continue;
            }
        }
        let at = cursor + at;
        let Some(end) = annotation_end(&input[at..]) else {
            break;
        };
        let inner = &input[at + "［＃".len()..at + end];
        if paired_ruby_start(inner).is_some() {
            depth += 1;
            nested = true;
        } else if paired_ruby_end(inner).is_some() {
            depth -= 1;
            if depth == 0 {
                pair = Some((at, at + end + '］'.len_utf8(), inner));
                break;
            }
        }
        cursor = at + end + '］'.len_utf8();
    }
    if let Some((end_start, end, end_note)) = pair {
        let (end_family, reading, side) = paired_ruby_end(end_note).unwrap();
        let body = &input[body_start..end_start];
        let parsed = if nested {
            None
        } else {
            Some(parse_aozora_line(body))
        };
        let base = char_len(text);
        let candidate = DecorationRange {
            start: base,
            end: base + parsed.as_ref().map_or(0, |p| char_len(&p.block.text)),
            kind: DecorationKind::Ruby,
            value: Some(reading.into()),
            side: side.map(str::to_owned),
        };
        let valid = family == end_family
            && !body.contains(['\n', '\r'])
            && !reading.is_empty()
            && !reading.contains(['「', '」', '［', '］', '\n', '\r'])
            && candidate.start < candidate.end
            && parsed.as_ref().is_some_and(|p| p.diagnostics.is_empty())
            && !ruby_conflicts(ranges, &candidate)
            && parsed.as_ref().is_some_and(|p| {
                let local = DecorationRange {
                    start: 0,
                    end: char_len(&p.block.text),
                    ..candidate.clone()
                };
                !ruby_conflicts(&p.block.ranges, &local)
            });
        if valid {
            let parsed = parsed.unwrap();
            text.push_str(&parsed.block.text);
            ranges.extend(parsed.block.ranges.into_iter().map(|mut r| {
                r.start += base;
                r.end += base;
                if let DecorationKind::NoteReference {
                    source_byte_offset, ..
                }
                | DecorationKind::Link {
                    source_byte_offset, ..
                } = &mut r.kind
                {
                    *source_byte_offset += body.as_ptr() as usize - input.as_ptr() as usize;
                }
                r
            }));
            ranges.push(candidate);
        } else {
            text.push_str(&input[pos..end]);
            diagnostics.push(ParseDiagnostic {
                byte_offset: pos,
                message: "不正・未対応または重複する開始／終了型ルビのため原文を残します".into(),
            });
        }
        pos = end;
    } else {
        text.push_str(raw);
        diagnostics.push(ParseDiagnostic {
            byte_offset: pos,
            message: "同じ行に対応するルビ終了注記がありません".into(),
        });
        pos += raw.len();
    }
    pos
}
