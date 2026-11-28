//! 原稿に明示した相互参照・HTTP(S)リンク。外部資源の取得は行わない。
use crate::*;
use std::collections::HashMap;

/// 初期対応はASCII表記のHTTP(S)絶対URL。日本語URLはパーセント符号化する。
pub fn valid_external_url(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return false;
    };
    if !url.is_ascii()
        || url.len() > 8192
        || url
            .bytes()
            .any(|b| b <= 32 || b >= 127 || b"\\\"<>`{}|^".contains(&b))
    {
        return false;
    }
    let mut i = 0;
    while i < url.len() {
        if url.as_bytes()[i] == b'%' {
            if i + 2 >= url.len()
                || !url.as_bytes()[i + 1..i + 3]
                    .iter()
                    .all(u8::is_ascii_hexdigit)
            {
                return false;
            }
            i += 2;
        }
        i += 1;
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let tail = &rest[host.len()..];
    if tail.contains(['[', ']']) || tail.matches('#').count() > 1 {
        return false;
    }
    if host.is_empty() || host.contains('@') {
        return false;
    }
    let (name, port) = if let Some(inner) = host.strip_prefix('[') {
        let Some((ip, tail)) = inner.split_once(']') else {
            return false;
        };
        if ip.parse::<std::net::Ipv6Addr>().is_err() {
            return false;
        }
        (
            "ipv6",
            if tail.is_empty() {
                None
            } else {
                let Some(p) = tail.strip_prefix(':') else {
                    return false;
                };
                Some(p)
            },
        )
    } else {
        let (name, port) = host
            .split_once(':')
            .map_or((host, None), |(n, p)| (n, Some(p)));
        if !name.split('.').all(|part| {
            !part.is_empty()
                && part.len() <= 63
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        }) {
            return false;
        }
        (name, port)
    };
    !name.is_empty()
        && port.is_none_or(|p| {
            !p.is_empty()
                && p.bytes().all(|b| b.is_ascii_digit())
                && p.parse::<u16>().is_ok_and(|n| n > 0)
        })
}

pub(crate) fn notation(note: &str) -> Option<(bool, &str, &str)> {
    let (external, rest) = if let Some(r) = note.strip_prefix("参照（") {
        (false, r)
    } else {
        (true, note.strip_prefix("外部リンク（")?)
    };
    let (target, label) = rest.split_once("）：")?;
    if label.trim().is_empty()
        || label
            .chars()
            .any(|c| c.is_control() || "［］《》｜".contains(c) || !crate::render::xml_char(c))
    {
        return None;
    }
    if if external {
        !valid_external_url(target)
    } else {
        !notes::valid_id(target)
    } {
        return None;
    }
    Some((external, target, label))
}
fn targets(blocks: &mut [Block], chapter: usize, map: &mut HashMap<String, Vec<usize>>) {
    for b in blocks {
        if let Block::Structured(StructuredBlock::ReferenceTarget { id, .. }) = b {
            map.entry(id.clone()).or_default().push(chapter);
        }
        if let Some(inner) = crate::illustrations::children_mut(b) {
            targets(inner, chapter, map)
        }
    }
}
fn lookup(book: &Book) -> HashMap<String, Vec<usize>> {
    let mut map = HashMap::new();
    for (i, c) in book.chapters.iter().enumerate() {
        targets(&mut c.blocks.clone(), i, &mut map)
    }
    map
}
fn protected(text: &TextBlock) -> Vec<(usize, usize)> {
    text.ranges
        .iter()
        .filter(|r| {
            matches!(
                r.kind,
                DecorationKind::Ruby
                    | DecorationKind::Warichu
                    | DecorationKind::RunInHeading
                    | DecorationKind::WindowHeading
            )
        })
        .map(|r| (r.start, r.end))
        .collect()
}
pub(crate) fn resolve(book: &mut Book, diagnostics: &mut Vec<ParseDiagnostic>) {
    let map = lookup(book);
    fn duplicates(
        blocks: &mut [Block],
        map: &HashMap<String, Vec<usize>>,
        d: &mut Vec<ParseDiagnostic>,
    ) {
        for b in blocks {
            if let Block::Structured(StructuredBlock::ReferenceTarget {
                id,
                source_byte_offset,
            }) = b
            {
                if map[id].len() != 1 {
                    d.push(ParseDiagnostic {
                        byte_offset: *source_byte_offset,
                        message: format!("参照先「{id}」が重複しているため原文を残します"),
                    });
                    *b = TextBlock {
                        text: format!("［＃参照先：{id}］"),
                        ranges: vec![],
                    }
                    .into();
                }
            }
            if let Some(inner) = crate::illustrations::children_mut(b) {
                duplicates(inner, map, d)
            }
        }
    }
    for c in &mut book.chapters {
        duplicates(&mut c.blocks, &map, diagnostics);
        notes::each_text_mut(&mut c.blocks, &mut |t| {
            let protected = protected(t);
            for r in &mut t.ranges {
                if let DecorationKind::Link {
                    external,
                    target,
                    chapter,
                    source_byte_offset,
                    ..
                } = &mut r.kind
                {
                    let valid = (*external || map.get(target).is_some_and(|v| v.len() == 1))
                        && !protected.iter().any(|&(a, b)| a < r.end && r.start < b);
                    if valid {
                        *chapter = Some(if *external { 0 } else { map[target][0] })
                    } else {
                        diagnostics.push(ParseDiagnostic{byte_offset:*source_byte_offset,message:format!("リンク「{target}」の参照先がないか重複、またはルビ・割り注等との交差が未対応のため原文を残します")});
                    }
                }
            }
        });
    }
}
pub(crate) fn validate_text(text: &TextBlock) -> Result<(), RenderError> {
    let chars: Vec<_> = text.text.chars().collect();
    for r in &text.ranges {
        if let DecorationKind::Link {
            target,
            label,
            external,
            chapter,
            ..
        } = &r.kind
        {
            if chapter.is_none() {
                continue;
            }
            let raw = chars
                .get(r.start..r.end)
                .map(|s| s.iter().collect::<String>());
            let matches = raw
                .as_deref()
                .and_then(|s| s.strip_prefix("［＃")?.strip_suffix('］'))
                .and_then(notation)
                == Some((*external, target.as_str(), label.as_str()));
            let overlap = chapter.is_some()
                && (protected(text)
                    .iter()
                    .any(|&(a, b)| a < r.end && r.start < b)
                    || text.ranges.iter().any(|other| {
                        !std::ptr::eq(other, r)
                            && (r.start < other.start && other.start < r.end
                                || r.start < other.end && other.end < r.end
                                || matches!(
                                    other.kind,
                                    DecorationKind::Link { .. }
                                        | DecorationKind::NoteReference { .. }
                                ) && other.start < r.end
                                    && r.start < other.end)
                    }));
            if !matches || overlap || (!external && *chapter == Some(usize::MAX)) {
                return Err(RenderError::InvalidMetadata(
                    "リンクの表示文字・範囲・参照先が不正です".into(),
                ));
            }
        }
    }
    Ok(())
}
pub(crate) fn validate(book: &Book) -> Result<(), RenderError> {
    let map = lookup(book);
    if map
        .iter()
        .any(|(id, chapters)| !notes::valid_id(id) || chapters.len() != 1)
    {
        return Err(RenderError::InvalidMetadata(
            "参照先IDが不正または重複しています".into(),
        ));
    }
    for c in &book.chapters {
        let mut error = None;
        notes::each_text_mut(&mut c.blocks.clone(), &mut |t| {
            for r in &t.ranges {
                if let DecorationKind::Link {
                    target,
                    external: false,
                    chapter: Some(ch),
                    ..
                } = &r.kind
                {
                    if map.get(target) != Some(&vec![*ch]) {
                        error = Some(RenderError::InvalidMetadata(
                            "リンクの参照先と章が一致しません".into(),
                        ))
                    }
                }
            }
        });
        if let Some(e) = error {
            return Err(e);
        }
    }
    Ok(())
}
