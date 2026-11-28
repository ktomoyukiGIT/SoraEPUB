//! 図版・キャプション・区切り線・章指定の単独注記。
use super::{aozora_number, parse_aozora_line, valid_asset_path, SeparatorStyle};

pub(crate) fn illustration(line: &str) -> Option<(String, String, Option<String>)> {
    for prefix in ["［＃挿絵（", "［＃図（", "［＃（"] {
        if let Some(rest) = line.strip_prefix(prefix) {
            let body = rest.strip_suffix('］')?;
            let (reference, caption) = body
                .split_once('：')
                .map_or((body, None), |(reference, caption)| {
                    (reference, Some(caption.replace('／', "\n")))
                });
            let path = reference
                .strip_suffix("）入る")
                .or_else(|| reference.strip_suffix('）'))?
                .split('、')
                .next()?;
            return valid_asset_path(path).then(|| (path.into(), "挿絵".into(), caption));
        }
    }
    if let Some(body) = line
        .strip_prefix("［＃")
        .and_then(|s| s.strip_suffix("）入る］"))
    {
        if let Some((alt, reference)) = body.rsplit_once('（') {
            let kind =
                alt.trim_end_matches(|c: char| c.is_ascii_digit() || ('０'..='９').contains(&c));
            let quotes_ok = if alt.contains(['「', '」']) {
                alt.strip_prefix('「')
                    .and_then(|s| s.split_once('」'))
                    .is_some_and(|(quoted, tail)| {
                        !quoted.is_empty()
                            && !quoted.contains(['「', '」'])
                            && tail == "のキャプション付きの図"
                    })
            } else {
                true
            };
            let safe_alt = quotes_ok
                && !alt.is_empty()
                && !alt.contains(['［', '］', '《', '》', '<', '>', '\r', '\n'])
                && ["図", "絵", "挿絵", "表", "写真"]
                    .iter()
                    .any(|name| kind.ends_with(name));
            let (path, size) = reference
                .split_once('、')
                .map_or((reference, None), |(p, s)| (p, Some(s)));
            let valid_size = size.is_none_or(|s| {
                s.strip_prefix('横')
                    .and_then(|s| s.split_once("×縦"))
                    .is_some_and(|(w, h)| {
                        [w, h].iter().all(|v| {
                            !v.is_empty()
                                && v.bytes().all(|c| c.is_ascii_digit())
                                && v.parse::<u32>().is_ok_and(|n| n > 0)
                        })
                    })
            });
            if safe_alt
                && valid_size
                && valid_asset_path(path)
                && path.rsplit_once('.').is_some_and(|(_, ext)| {
                    ["png", "jpg", "jpeg", "gif"].contains(&ext.to_ascii_lowercase().as_str())
                })
            {
                return Some((path.into(), alt.into(), None));
            }
        }
    }
    let mut rest = line.strip_prefix("<img")?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    rest = rest.strip_suffix('>')?.trim_end().trim_end_matches('/');
    let mut src = None;
    let mut alt = String::new();
    while !rest.trim().is_empty() {
        rest = rest.trim_start();
        let end = rest.find(|c: char| c == '=' || c.is_whitespace())?;
        let name = &rest[..end];
        rest = rest[end..].trim_start().strip_prefix('=')?.trim_start();
        let quote = rest.chars().next()?;
        if quote != '\'' && quote != '"' {
            return None;
        }
        rest = &rest[1..];
        let end = rest.find(quote)?;
        let value = &rest[..end];
        if name == "src" {
            if src.is_some() {
                return None;
            }
            src = Some(value.to_string());
        }
        if name == "alt" {
            alt = value.to_string();
        }
        rest = &rest[end + 1..];
    }
    let path = src?;
    valid_asset_path(&path).then_some((path, alt, None))
}

pub(super) fn caption_content(line: &str) -> Option<&str> {
    if let Some(content) = line
        .strip_prefix("［＃キャプション］")
        .and_then(|s| s.strip_suffix("［＃キャプション終わり］"))
    {
        return (!content.is_empty()).then_some(content);
    }
    let (content, note) = line.rsplit_once("［＃「")?;
    let target = note.strip_suffix("」はキャプション］")?;
    if content.is_empty() || target.is_empty() || target.contains(['［', '］', '《', '》']) {
        return None;
    }
    let parsed = parse_aozora_line(content);
    (parsed.diagnostics.is_empty() && parsed.block.text == target).then_some(content)
}

// SoraEPUB拡張。単独行だけを受理し、不正な指定は通常の未解決注記として残す。
pub(super) fn separator_note(line: &str) -> Option<(SeparatorStyle, u16)> {
    let inner = line.strip_prefix("［＃区切り線、")?.strip_suffix('］')?;
    let (style, length) = inner.split_once('、')?;
    let style = match style {
        "実線" => SeparatorStyle::Solid,
        "破線" => SeparatorStyle::Dashed,
        "点線" => SeparatorStyle::Dotted,
        _ => return None,
    };
    let length = length
        .strip_suffix('字')
        .and_then(aozora_number)
        .filter(|n| *n > 0)?;
    Some((style, length))
}

pub(super) fn section_note(line: &str) -> Option<(Vec<String>, Option<String>)> {
    let (title, image) = if let Some(title) = line
        .strip_prefix("［＃章：")
        .and_then(|s| s.strip_suffix('］'))
    {
        (title, None)
    } else {
        let body = line.strip_prefix("［＃章扉（")?.strip_suffix('］')?;
        let (image, title) = body.split_once("）：")?;
        if !valid_asset_path(image) {
            return None;
        }
        (title, Some(image.to_string()))
    };
    let path: Vec<String> = title.split('／').map(|s| s.trim().to_string()).collect();
    if path.iter().any(|s| s.is_empty()) {
        return None;
    }
    Some((path, image))
}
