//! 原稿の改行・改ページ・図版境界で区切る。注記内部は分割せず保持する。
use super::{accents, annotation_end, caption_content, illustration};

pub(super) fn source_parts(source: &str) -> Vec<(&str, bool)> {
    let mut parts = Vec::new();
    for segment in source.split_inclusive(['\n', '\u{c}']) {
        if caption_content(segment.trim_end_matches(['\r', '\n', '\u{c}'])).is_some() {
            parts.push((segment, true));
            continue;
        }
        let mut start = 0;
        let mut protected_end = 0;
        for (at, _) in segment.char_indices() {
            if at < start || at < protected_end {
                continue;
            }
            let rest = &segment[at..];
            if rest.starts_with('《') && !rest.starts_with("《《") {
                protected_end = at
                    + rest
                        .find('》')
                        .map(|end| end + '》'.len_utf8())
                        .unwrap_or(rest.len());
                continue;
            }
            if rest.starts_with("［＃") && !rest.starts_with("［＃（") {
                if let Some(close) = annotation_end(rest) {
                    let end = at + close + '］'.len_utf8();
                    if illustration(&segment[at..end]).is_some() {
                        if at > start {
                            parts.push((&segment[start..at], false));
                        }
                        parts.push((&segment[at..end], false));
                        start = end;
                        continue;
                    }
                    if rest["［＃".len()..close].contains("［＃") {
                        protected_end = end;
                        continue;
                    }
                }
            }
            if rest.starts_with("［＃「") || rest.starts_with("［＃ルビの") {
                protected_end = at
                    + annotation_end(rest)
                        .map(|end| end + '］'.len_utf8())
                        .unwrap_or(rest.len());
                continue;
            }
            if rest.starts_with("［＃（") {
                protected_end = at
                    + annotation_end(rest)
                        .map(|end| end + '］'.len_utf8())
                        .unwrap_or(rest.len());
                continue;
            }
            // Do not turn tags/illustrations inside literal or gaiji scopes into figures.
            if let Some(literal) = rest.strip_prefix("《《") {
                if let Some(close) = literal.find("》》") {
                    protected_end = at + "《《".len() + close + "》》".len();
                    continue;
                }
            }
            if rest.starts_with("※［＃") {
                protected_end = at
                    + annotation_end(&rest['※'.len_utf8()..])
                        .map(|end| '※'.len_utf8() + end + '］'.len_utf8())
                        .unwrap_or(rest.len());
                continue;
            }
            // Keep unsupported accent scopes atomic before splitting images.
            if let Some((len, _)) = accents::candidate(rest) {
                protected_end = at + len;
                continue;
            }
            let end = if rest.starts_with("<img") {
                rest.find('>').map(|p| at + p + 1)
            } else if rest.starts_with("［＃挿絵（")
                || rest.starts_with("［＃図（")
                || rest.starts_with("［＃（")
            {
                rest.find('］').map(|p| at + p + '］'.len_utf8())
            } else {
                None
            };
            if let Some(end) = end {
                if illustration(&segment[at..end]).is_some() {
                    if at > start {
                        parts.push((&segment[start..at], false));
                    }
                    parts.push((&segment[at..end], false));
                    start = end;
                }
            }
        }
        if start < segment.len() {
            parts.push((&segment[start..], start == 0));
        }
    }
    parts
}
