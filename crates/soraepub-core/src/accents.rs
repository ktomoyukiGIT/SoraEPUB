//! 青空文庫の公式アクセント分解表にある明示対応だけを使用する。
//! 出典: https://www.aozora.gr.jp/accent_separation.html (2018-07-07)
//! 一般のUnicode正規化や未掲載の大文字形の推測はしない。
const MAPPING: &[(&str, &str)] = &[
    ("ae&", "æ"),
    ("AE&", "Æ"),
    ("oe&", "œ"),
    ("OE&", "Œ"),
    ("a`", "à"),
    ("a'", "á"),
    ("a^", "â"),
    ("a~", "ã"),
    ("a:", "ä"),
    ("a&", "å"),
    ("a_", "ā"),
    ("c,", "ç"),
    ("c'", "ć"),
    ("c^", "ĉ"),
    ("d/", "đ"),
    ("e`", "è"),
    ("e'", "é"),
    ("e^", "ê"),
    ("e:", "ë"),
    ("e_", "ē"),
    ("e~", "ẽ"),
    ("g^", "ĝ"),
    ("h^", "ĥ"),
    ("h/", "ħ"),
    ("i`", "ì"),
    ("i'", "í"),
    ("i^", "î"),
    ("i:", "ï"),
    ("i_", "ī"),
    ("i/", "ɨ"),
    ("i~", "ĩ"),
    ("j^", "ĵ"),
    ("l/", "ł"),
    ("l'", "ĺ"),
    ("m'", "ḿ"),
    ("n`", "ǹ"),
    ("n~", "ñ"),
    ("n'", "ń"),
    ("o`", "ò"),
    ("o'", "ó"),
    ("o^", "ô"),
    ("o~", "õ"),
    ("o:", "ö"),
    ("o/", "ø"),
    ("o_", "ō"),
    ("r'", "ŕ"),
    ("s'", "ś"),
    ("s,", "ş"),
    ("s^", "ŝ"),
    ("t,", "ţ"),
    ("u`", "ù"),
    ("u'", "ú"),
    ("u^", "û"),
    ("u:", "ü"),
    ("u_", "ū"),
    ("u&", "ů"),
    ("u~", "ũ"),
    ("y'", "ý"),
    ("y:", "ÿ"),
    ("z'", "ź"),
    ("A`", "À"),
    ("A'", "Á"),
    ("A^", "Â"),
    ("A~", "Ã"),
    ("A:", "Ä"),
    ("A&", "Å"),
    ("A_", "Ā"),
    ("C,", "Ç"),
    ("C'", "Ć"),
    ("C^", "Ĉ"),
    ("D/", "Đ"),
    ("E`", "È"),
    ("E'", "É"),
    ("E^", "Ê"),
    ("E:", "Ë"),
    ("E_", "Ē"),
    ("E~", "Ẽ"),
    ("G^", "Ĝ"),
    ("H^", "Ĥ"),
    ("I`", "Ì"),
    ("I'", "Í"),
    ("I^", "Î"),
    ("I:", "Ï"),
    ("I_", "Ī"),
    ("I~", "Ĩ"),
    ("J^", "Ĵ"),
    ("L/", "Ł"),
    ("L'", "Ĺ"),
    ("M'", "Ḿ"),
    ("N`", "Ǹ"),
    ("N~", "Ñ"),
    ("N'", "Ń"),
    ("O`", "Ò"),
    ("O'", "Ó"),
    ("O^", "Ô"),
    ("O~", "Õ"),
    ("O:", "Ö"),
    ("O/", "Ø"),
    ("O_", "Ō"),
    ("R'", "Ŕ"),
    ("S'", "Ś"),
    ("S,", "Ş"),
    ("S^", "Ŝ"),
    ("T,", "Ţ"),
    ("U`", "Ù"),
    ("U'", "Ú"),
    ("U^", "Û"),
    ("U:", "Ü"),
    ("U_", "Ū"),
    ("U&", "Ů"),
    ("U~", "Ũ"),
    ("Y'", "Ý"),
    ("Z'", "Ź"),
    ("s&", "ß"),
];

// Longest match: ae& must not be consumed as a + e + &.
fn resolve(input: &str) -> Option<(&'static str, usize)> {
    MAPPING
        .iter()
        .find_map(|&(key, value)| input.starts_with(key).then_some((value, key.len())))
}

/// A candidate is consumed atomically, including unsupported nesting/markup.
/// No recognized code means ordinary brackets: let the usual parser handle it.
pub(crate) fn candidate(input: &str) -> Option<(usize, Result<String, ()>)> {
    let body = input.strip_prefix('〔')?;
    let mut depth = 1;
    let mut close = None;
    let mut nested = false;
    for (at, c) in body.char_indices() {
        match c {
            '〔' => {
                depth += 1;
                nested = true;
            }
            '〕' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(at);
                    break;
                }
            }
            '\r' | '\n' => break,
            _ => {}
        }
    }
    let end = close.unwrap_or_else(|| body.find(['\r', '\n']).unwrap_or(body.len()));
    let body = &body[..end];
    let mut converted = String::new();
    let mut cursor = 0;
    let mut found = false;
    while cursor < body.len() {
        if let Some((value, len)) = resolve(&body[cursor..]) {
            converted.push_str(value);
            cursor += len;
            found = true;
        } else {
            let c = body[cursor..].chars().next().unwrap();
            converted.push(c);
            cursor += c.len_utf8();
        }
    }
    if !found {
        return None;
    }
    let len = '〔'.len_utf8() + end + close.map_or(0, |_| '〕'.len_utf8());
    let valid = close.is_some()
        && !nested
        && body
            .bytes()
            .all(|b| (0x20..=0x7e).contains(&b) && !b"<>|".contains(&b));
    Some((len, if valid { Ok(converted) } else { Err(()) }))
}
