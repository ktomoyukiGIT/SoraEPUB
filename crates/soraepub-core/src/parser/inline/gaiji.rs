//! 明示コードと画像参照による外字。説明文から文字や画像を推測しない。
use super::{
    annotation_end, char_len, jisx0213, push_iteration, valid_asset_path, xml_char, DecorationKind,
    DecorationRange, ParseDiagnostic,
};

// Only the complete, explicitly coded gaiji form is resolved. Descriptions
// are opaque; never guess a character from its shape or source location.
pub(super) fn coded_gaiji(note: &str) -> Option<String> {
    let mut fields = note.split('、');
    let description = fields.next()?;
    if description.is_empty() {
        return None;
    }
    let code = fields.next()?;
    if let Some(location) = fields.next() {
        let parts: Vec<_> = location.split('-').collect();
        if !(parts.len() == 2 || parts.len() == 3)
            || !parts[0].bytes().all(|b| b.is_ascii_digit())
            || parts[0].is_empty()
            || !parts.last()?.bytes().all(|b| b.is_ascii_digit())
            || parts.last()?.is_empty()
            || (parts.len() == 3
                && !matches!(parts[1], "上" | "中" | "下" | "一" | "二" | "三" | "四"))
        {
            return None;
        }
    }
    if fields.next().is_some() {
        return None;
    }
    let Some(code) = code.strip_prefix("U+") else {
        return jisx0213::resolve(code).map(str::to_owned);
    };
    if !(4..=6).contains(&code.len()) || !code.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(code, 16).ok()?;
    let ch = char::from_u32(value)?;
    // Reject controls, noncharacters, private use, and isolated format/variation
    // characters. No normalization or further notation parsing of the result.
    if ch.is_control()
        || value == 0x7f
        || matches!(value, 0x80..=0x9f | 0xad | 0x600..=0x605 | 0x61c | 0x6dd | 0x70f | 0x890..=0x891 | 0x8e2 | 0x180e | 0x200b..=0x200f | 0x2028..=0x202e | 0x2060..=0x206f | 0xd800..=0xf8ff | 0xfdd0..=0xfdef | 0xfe00..=0xfe0f | 0xfeff | 0xfff9..=0xfffb | 0x110bd | 0x110cd | 0x13430..=0x1345f | 0x1bca0..=0x1bca3 | 0x1d173..=0x1d17a | 0xe0000..=0xe0fff | 0xf0000..=0x10ffff)
        || value & 0xffff >= 0xfffe
    {
        return None;
    }
    Some(ch.to_string())
}

pub(crate) fn valid_gaiji_path(path: &str) -> bool {
    valid_asset_path(path)
        && path.rsplit_once('.').is_some_and(|(_, ext)| {
            ["png", "jpg", "jpeg", "gif"].contains(&ext.to_ascii_lowercase().as_str())
        })
}

// SoraEPUB extension. No mapping from descriptions or JIS codes to images.
pub(crate) fn image_gaiji(raw: &str) -> Option<(String, String)> {
    let body = raw.strip_prefix("※［＃画像外字（")?.strip_suffix('］')?;
    let (path, alt) = body.split_once("）：")?;
    if !valid_gaiji_path(path)
        || alt.trim().is_empty()
        || alt
            .chars()
            .any(|c| !xml_char(c) || c.is_control() || "［］《》".contains(c))
    {
        return None;
    }
    Some((path.into(), alt.into()))
}

// 外字の受理・原文保持を反映し、消費した場合だけ次の原稿位置を返す。
// 走査と原稿位置対応の記録は呼出し側に維持する。
pub(super) fn apply_gaiji(
    rest: &str,
    pos: usize,
    text: &mut String,
    ranges: &mut Vec<DecorationRange>,
    diagnostics: &mut Vec<ParseDiagnostic>,
) -> Option<usize> {
    if let Some(note) = rest.strip_prefix("※［＃") {
        if note.starts_with("画像外字") {
            let raw_len = annotation_end(&rest['※'.len_utf8()..])
                .map(|at| '※'.len_utf8() + at + '］'.len_utf8())
                .unwrap_or(rest.len());
            let raw = &rest[..raw_len];
            if let Some((path, alt)) = image_gaiji(raw) {
                let start = char_len(text);
                text.push('※');
                ranges.push(DecorationRange {
                    start,
                    end: start + 1,
                    kind: DecorationKind::GaijiImage {
                        path,
                        alt,
                        source: raw.into(),
                    },
                    value: None,
                    side: None,
                });
            } else {
                text.push_str(raw);
                diagnostics.push(ParseDiagnostic {
                    byte_offset: pos,
                    message: "不正または未終了の画像外字指定のため原文を残します".into(),
                });
            }
            return Some(pos + raw_len);
        }
        if let Some(close) = note.find('］') {
            let raw_len = "※［＃".len() + close + '］'.len_utf8();
            if let Some(value) = coded_gaiji(&note[..close]) {
                if value == "〱" || value == "〲" {
                    push_iteration(text, ranges, value.chars().next().unwrap());
                } else {
                    text.push_str(&value);
                }
            } else {
                text.push_str(&rest[..raw_len]);
                diagnostics.push(ParseDiagnostic {
                    byte_offset: pos,
                    message: "未対応または不正な外字指定のため原文を残します".into(),
                });
            }
            return Some(pos + raw_len);
        }
    }
    None
}
