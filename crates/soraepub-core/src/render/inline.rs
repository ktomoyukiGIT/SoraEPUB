//! 文字範囲・ルビ・装飾・割り注・訓点の描画。
use super::escape_html;
use crate::notes;
use crate::parser::{
    image_gaiji, is_kunten, kunten_parent, range_intersects, valid_gaiji_path, valid_kunten_value,
};
use crate::{DecorationKind, DecorationRange, RenderError, TextBlock};

/// Partition a subrange at all non-ruby decoration boundaries. Crossing decorations
/// remain independent; no fragile textual replacement is performed.
fn render_decorated(
    chars: &[char],
    ranges: &[DecorationRange],
    start: usize,
    end: usize,
    include_end_kunten: bool,
) -> String {
    let mut cuts = vec![start, end];
    for r in ranges
        .iter()
        .filter(|r| r.kind != DecorationKind::Ruby && range_intersects(r, start, end))
    {
        cuts.push(r.start.max(start));
        cuts.push(r.end.min(end));
    }
    cuts.sort_unstable();
    cuts.dedup();
    let mut output = String::new();
    for pair in cuts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a == b {
            continue;
        }
        let segment: String = chars[a..b].iter().collect();
        let mut classes: Vec<String> = ranges
            .iter()
            .filter(|r| {
                !matches!(
                    r.kind,
                    DecorationKind::Ruby
                        | DecorationKind::GaijiImage { .. }
                        | DecorationKind::NoteReference { .. }
                        | DecorationKind::Link { .. }
                ) && r.start <= a
                    && r.end >= b
                    && r.start != r.end
            })
            .map(|r| {
                match r.kind {
                    DecorationKind::Emphasis => "emphasis",
                    DecorationKind::EditorialNote => "notes",
                    DecorationKind::IterationMark => "iteration-mark",
                    DecorationKind::Underline => "underline",
                    DecorationKind::Bold => "bold",
                    DecorationKind::Italic => "italic",
                    DecorationKind::TateChuYoko => "tcy",
                    DecorationKind::Superscript => "superscript",
                    DecorationKind::Subscript => "subscript",
                    DecorationKind::Frame => "frame",
                    DecorationKind::Horizontal => "inline-horizontal",
                    DecorationKind::Gothic => "gothic",
                    DecorationKind::Large => "large",
                    DecorationKind::Small => "small",
                    DecorationKind::Warichu => "warichu-fallback",
                    DecorationKind::RunInHeading => "run-in-heading-fallback",
                    DecorationKind::WindowHeading => "window-heading-fallback",
                    DecorationKind::NoteReference { .. }
                    | DecorationKind::Link { .. }
                    | DecorationKind::Ruby
                    | DecorationKind::GaijiImage { .. }
                    | DecorationKind::Kaeriten
                    | DecorationKind::Okurigana
                    | DecorationKind::InlineEndAligned => unreachable!(),
                }
                .to_string()
            })
            .collect();
        for range in ranges
            .iter()
            .filter(|r| r.start <= a && r.end >= b && r.start != r.end)
        {
            if range.kind == DecorationKind::Emphasis {
                if let Some(style) = range.value.as_deref().filter(|v| {
                    [
                        "open-sesame",
                        "circle",
                        "open-circle",
                        "triangle",
                        "open-triangle",
                        "double-circle",
                        "fisheye",
                        "cross",
                    ]
                    .contains(v)
                }) {
                    classes.push(format!("emphasis-{style}"));
                }
                if range.side.as_deref() == Some("left") {
                    classes.push("emphasis-left".into());
                }
            }
            if range.kind == DecorationKind::Underline {
                if let Some(style) = range
                    .value
                    .as_deref()
                    .filter(|v| ["double", "dotted", "dashed", "wavy"].contains(v))
                {
                    classes.push(format!("underline-{style}"));
                }
                if range.side.as_deref() == Some("left") {
                    classes.push("underline-left".into());
                }
            }
            if matches!(range.kind, DecorationKind::Large | DecorationKind::Small) {
                let step = range
                    .value
                    .as_deref()
                    .and_then(|v| v.parse::<u16>().ok())
                    .unwrap_or(1)
                    .clamp(1, 6);
                classes.push(format!(
                    "size-{}-{step}",
                    if range.kind == DecorationKind::Large {
                        "large"
                    } else {
                        "small"
                    }
                ));
            }
        }
        classes.sort_unstable();
        classes.dedup();
        let content = ranges
            .iter()
            .find_map(|r| {
                if r.start != a || r.end != b {
                    return None;
                }
                if let DecorationKind::Link {
                    target,
                    label,
                    external,
                    chapter: Some(chapter),
                    ..
                } = &r.kind
                {
                    let href = if *external {
                        target.clone()
                    } else {
                        format!("chapter{}.xhtml#xref-{target}", chapter + 1)
                    };
                    return Some(format!(
                        "<a class=\"{}\" href=\"{}\" data-source-length=\"{}\">{}</a>",
                        if *external {
                            "external-link"
                        } else {
                            "cross-reference"
                        },
                        escape_html(&href),
                        segment.encode_utf16().count(),
                        escape_html(label)
                    ));
                }
                if let DecorationKind::NoteReference {
                    id,
                    number,
                    chapter,
                    reference,
                    ..
                } = &r.kind
                {
                    return (*number > 0 && notes::valid_id(id)).then(|| {
                        notes::reference(
                            id,
                            *number,
                            *chapter,
                            *reference,
                            segment.encode_utf16().count(),
                        )
                    });
                }
                if let DecorationKind::GaijiImage { path, alt, .. } = &r.kind {
                    Some(format!(
                        "<img class=\"gaiji\" src=\"../images/{}\" alt=\"{}\"/>",
                        escape_html(path),
                        escape_html(alt)
                    ))
                } else if r.kind == DecorationKind::IterationMark {
                    Some(format!(
                        "<span class=\"iteration-glyph\">{}</span>",
                        if chars[a] == '〱' {
                            "〳〵"
                        } else {
                            "〴〵"
                        }
                    ))
                } else {
                    None
                }
            })
            .unwrap_or_else(|| escape_html(&segment));
        if classes.is_empty() {
            output.push_str(&content);
        } else {
            output.push_str("<span class=\"");
            output.push_str(&classes.join(" "));
            output.push_str("\">");
            output.push_str(&content);
            output.push_str("</span>");
        }
        if b < end || include_end_kunten {
            output.push_str(&render_kunten_at(ranges, b));
        }
    }
    output
}

fn text_fragment(
    block: &TextBlock,
    chars: &[char],
    start: usize,
    end: usize,
) -> Result<String, RenderError> {
    let ranges = block
        .ranges
        .iter()
        .filter(|r| r.kind != DecorationKind::Warichu && range_intersects(r, start, end))
        .map(|r| {
            let mut clipped = r.clone();
            clipped.start = r.start.max(start) - start;
            clipped.end = r.end.min(end) - start;
            clipped
        })
        .collect();
    render_text_block(&TextBlock {
        text: chars[start..end].iter().collect(),
        ranges,
    })
}
pub(crate) fn complex_warichu(ranges: &[DecorationRange], chars: &[char]) -> bool {
    let mut spans: Vec<_> = ranges
        .iter()
        .filter(|r| r.kind == DecorationKind::Warichu && r.start < r.end)
        .collect();
    spans.sort_by_key(|r| (r.start, r.end));
    spans.windows(2).any(|p| p[0].end > p[1].start)
        || spans.iter().any(|w| {
            ranges
                .iter()
                .filter(|r| r.kind == DecorationKind::Ruby)
                .any(|r| {
                    (r.start < w.start && w.start < r.end)
                        || (r.start < w.end && w.end < r.end)
                        || (r.start < w.end
                            && w.start < r.end
                            && (r.start.max(w.start)..r.end.min(w.end)).any(|i| chars[i] == '\n'))
                })
        })
}
fn combining_tail(c: char) -> bool {
    matches!(c,'\u{0300}'..='\u{036f}'|'\u{3099}'..='\u{309a}'|'\u{fe00}'..='\u{fe0f}'|'\u{e0100}'..='\u{e01ef}'|'\u{200d}')
}
// 画面のピクセル幅ではなく文字幅の近似で、縦横/EPUB共通の二行分割を選ぶ。
// 原稿は変更せず、明示改行は呼出側で優先する。
fn warichu_split(block: &TextBlock, chars: &[char], start: usize, end: usize) -> usize {
    fn width(c: char) -> usize {
        if combining_tail(c) {
            0
        } else if c.is_ascii()
            || ('\u{00a0}'..='\u{024f}').contains(&c)
            || ('\u{ff61}'..='\u{ff9f}').contains(&c)
        {
            1
        } else {
            2
        }
    }
    fn opening(c: char) -> bool {
        "（〔［｛〈《「『【〖〘〚([{".contains(c)
    }
    fn closing(c: char) -> bool {
        "、。，．！？：；）〕］｝〉》」』】〗〙〛)]},.!?:;ぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮヵヶーゝゞヽヾ々〻〱〲〳〴〵".contains(c)
    }
    let total: usize = chars[start..end].iter().map(|c| width(*c)).sum();
    let mut prefix = 0usize;
    let mut candidates = Vec::new();
    for split in start + 1..end {
        prefix += width(chars[split - 1]);
        if combining_tail(chars[split])
            || chars[split - 1] == '\u{200d}'
            || block
                .ranges
                .iter()
                .any(|r| r.kind == DecorationKind::Ruby && r.start < split && split < r.end)
        {
            continue;
        }
        let balance = total.abs_diff(2 * prefix);
        let mut previous = split - 1;
        while previous > start && "）〕］｝〉》」』】)]}".contains(chars[previous]) {
            previous -= 1;
        }
        let quality = if "。！？!?".contains(chars[previous]) {
            0
        } else if "、，,；;".contains(chars[previous]) {
            1
        } else if chars[split - 1].is_whitespace() {
            2
        } else {
            3
        };
        candidates.push((
            split,
            balance,
            quality,
            !opening(chars[split - 1]) && !closing(chars[split]),
        ));
    }
    // 禁則を満たす候補がなければ、ルビ/結合文字だけを保護して分ける。
    let strict = candidates.iter().any(|c| c.3);
    let valid: Vec<_> = candidates.iter().filter(|c| !strict || c.3).collect();
    // 極端な長短を避け、中央付近に自然な切れ目がある場合だけ優先する。
    valid
        .iter()
        .filter(|c| c.2 < 3 && c.1 <= total / 4 + 1)
        .min_by_key(|c| (c.2, c.1, std::cmp::Reverse(c.0)))
        .or_else(|| valid.iter().min_by_key(|c| (c.1, std::cmp::Reverse(c.0))))
        .map_or(end, |c| c.0)
}
fn render_warichu(block: &TextBlock, chars: &[char]) -> Option<Result<String, RenderError>> {
    let mut spans: Vec<_> = block
        .ranges
        .iter()
        .filter(|r| r.kind == DecorationKind::Warichu && r.start < r.end)
        .collect();
    if spans.is_empty() {
        return None;
    }
    spans.sort_by_key(|r| (r.start, r.end));
    if complex_warichu(&block.ranges, chars) {
        return None;
    }
    Some((|| {
        let mut out = String::new();
        let mut cursor = 0;
        for span in spans {
            out.push_str(&text_fragment(block, chars, cursor, span.start)?);
            let breaks: Vec<_> = (span.start..span.end)
                .filter(|i| chars[*i] == '\n')
                .collect();
            let mut segments = Vec::new();
            if breaks.is_empty() {
                let split = warichu_split(block, chars, span.start, span.end);
                segments.push((span.start, split));
                segments.push((split, span.end));
            } else {
                let mut from = span.start;
                for at in breaks {
                    segments.push((from, at));
                    from = at + 1;
                }
                segments.push((from, span.end));
            }
            out.push_str("<span class=\"warichu\"><span class=\"warichu-content\">");
            for (start, end) in segments {
                out.push_str("<span class=\"warichu-line\">");
                out.push_str(&text_fragment(block, chars, start, end)?);
                out.push_str("</span>");
            }
            out.push_str("</span></span>");
            cursor = span.end;
        }
        out.push_str(&text_fragment(block, chars, cursor, chars.len())?);
        Ok(out)
    })())
}

pub(crate) fn is_inline_heading(kind: &DecorationKind) -> bool {
    matches!(
        kind,
        DecorationKind::RunInHeading | DecorationKind::WindowHeading
    )
}
pub(crate) fn complex_inline_headings(ranges: &[DecorationRange]) -> bool {
    let headings: Vec<_> = ranges
        .iter()
        .filter(|r| is_inline_heading(&r.kind) && r.start < r.end)
        .collect();
    headings.iter().any(|h| {
        ranges.iter().any(|r| {
            if std::ptr::eq(*h, r) || r.start >= h.end || h.start >= r.end {
                return false;
            }
            is_inline_heading(&r.kind)
                || r.kind == DecorationKind::Warichu
                || (r.kind == DecorationKind::Ruby
                    && ((r.start < h.start && h.start < r.end)
                        || (r.start < h.end && h.end < r.end)))
        })
    })
}
pub(crate) fn inline_heading_level(range: &DecorationRange) -> &str {
    range
        .value
        .as_deref()
        .map(|v| v.split(':').next().unwrap_or(v))
        .filter(|v| matches!(*v, "2" | "3" | "4"))
        .unwrap_or("3")
}
fn render_inline_headings(
    block: &TextBlock,
    chars: &[char],
) -> Option<Result<String, RenderError>> {
    let mut headings: Vec<_> = block
        .ranges
        .iter()
        .filter(|r| is_inline_heading(&r.kind) && r.start < r.end)
        .collect();
    if headings.is_empty() || complex_inline_headings(&block.ranges) {
        return None;
    }
    headings.sort_by_key(|r| (r.start, r.end));
    let fragment = |start: usize, end: usize| {
        let ranges = block
            .ranges
            .iter()
            .filter(|r| !is_inline_heading(&r.kind) && range_intersects(r, start, end))
            .map(|r| {
                let mut clipped = r.clone();
                clipped.start = r.start.max(start) - start;
                clipped.end = r.end.min(end) - start;
                clipped
            })
            .collect();
        render_text_block(&TextBlock {
            text: chars[start..end].iter().collect(),
            ranges,
        })
    };
    Some((|| {
        let mut out = String::new();
        let mut cursor = 0;
        for heading in headings {
            out.push_str(&fragment(cursor, heading.start)?);
            let level = inline_heading_level(heading);
            let class = if heading.kind == DecorationKind::RunInHeading {
                "run-in-heading"
            } else {
                "window-heading"
            };
            let window = heading.kind == DecorationKind::WindowHeading;
            let measure = if window {
                let lines = if heading.value.as_deref().is_some_and(|v| v.ends_with(":3")) {
                    3
                } else {
                    2
                };
                let size = match level {
                    "2" => 1.2,
                    "4" => 1.0,
                    _ => 1.1,
                };
                // 箱の行取りは本文の行送り、見出しの長さだけは見出し文字の大きさから求める。
                // ルビ付きの列を狭い箱内で折り返すと、書体によって読みが箱外へ出る。
                // ルビを含む場合は一列分の長さを確保し、本文の行取り幅は維持する。
                let length = heading.end - heading.start;
                let inline_chars = if block.ranges.iter().any(|range| {
                    range.kind == DecorationKind::Ruby
                        && range.start >= heading.start
                        && range.end <= heading.end
                }) {
                    length
                } else {
                    length.div_ceil(lines)
                };
                format!(
                    " style=\"--window-lines:{lines};inline-size:{:.2}em\"",
                    inline_chars.max(1) as f64 * size + 1.0
                )
            } else {
                String::new()
            };
            out.push_str(&format!("<span class=\"{class} inline-heading-level-{level}\" role=\"heading\" aria-level=\"{level}\"{measure}>"));
            if window {
                out.push_str(&format!(
                    "<span class=\"window-heading-content inline-heading-level-{level}\">"
                ));
            }
            out.push_str(&fragment(heading.start, heading.end)?);
            if window {
                out.push_str("</span>");
            }
            out.push_str("</span>");
            cursor = heading.end;
        }
        out.push_str(&fragment(cursor, chars.len())?);
        Ok(out)
    })())
}

/// Render text and ruby using scalar ranges. Ruby base text may carry any number
/// of crossing/overlapping non-ruby decorations; ruby readings are escaped.
/// Identical bases may carry one reading on each side; other ruby overlaps are rejected.
pub fn render_text_block(block: &TextBlock) -> Result<String, RenderError> {
    let chars: Vec<char> = block.text.chars().collect();
    let len = chars.len();
    crate::links::validate_text(block)?;
    for r in &block.ranges {
        if r.start > r.end || r.end > len {
            return Err(RenderError::InvalidRange {
                start: r.start,
                end: r.end,
                len,
            });
        }
        if r.kind == DecorationKind::InlineEndAligned
            && (r.start >= r.end
                || r.end != len
                || !r.value.as_deref().is_some_and(|v| v.parse::<u16>().is_ok())
                || block
                    .ranges
                    .iter()
                    .filter(|other| other.kind == r.kind)
                    .count()
                    != 1
                || block.ranges.iter().any(|other| {
                    (other.kind == DecorationKind::Ruby
                        || other.kind == DecorationKind::Warichu
                        || is_inline_heading(&other.kind))
                        && other.start < r.start
                        && r.start < other.end
                }))
        {
            return Err(RenderError::InvalidInlineEndAligned);
        }
        if r.kind == DecorationKind::IterationMark
            && (r.end != r.start + 1 || !matches!(chars.get(r.start), Some('〱' | '〲')))
        {
            return Err(RenderError::InvalidIterationMark);
        }
        if is_kunten(&r.kind)
            && (r.start != r.end
                || r.start == 0
                || !kunten_parent(&block.text, &block.ranges, r.start)
                || !r
                    .value
                    .as_deref()
                    .is_some_and(|v| valid_kunten_value(&r.kind, v))
                || block.ranges.iter().any(|other| {
                    other.kind == DecorationKind::Ruby
                        && other.start < r.start
                        && r.start < other.end
                })
                || block
                    .ranges
                    .iter()
                    .filter(|other| other.kind == r.kind && other.start == r.start)
                    .count()
                    != 1)
        {
            return Err(RenderError::InvalidKunten);
        }
        if let DecorationKind::GaijiImage { path, alt, source } = &r.kind {
            if !valid_gaiji_path(path) {
                return Err(RenderError::InvalidAssetPath(path.clone()));
            }
            if r.end != r.start + 1
                || chars.get(r.start) != Some(&'※')
                || image_gaiji(source).as_ref() != Some(&(path.clone(), alt.clone()))
                || block
                    .ranges
                    .iter()
                    .filter(|other| {
                        matches!(other.kind, DecorationKind::GaijiImage { .. })
                            && other.start == r.start
                    })
                    .count()
                    != 1
            {
                return Err(RenderError::InvalidGaijiImage);
            }
        }
    }
    if let Some(span) = block
        .ranges
        .iter()
        .find(|r| r.kind == DecorationKind::InlineEndAligned)
    {
        let fragment = |start: usize, end: usize| {
            let ranges = block
                .ranges
                .iter()
                .filter(|r| {
                    r.kind != DecorationKind::InlineEndAligned && range_intersects(r, start, end)
                })
                .map(|r| {
                    let mut clipped = r.clone();
                    clipped.start = r.start.max(start) - start;
                    clipped.end = r.end.min(end) - start;
                    clipped
                })
                .collect();
            render_text_block(&TextBlock {
                text: chars[start..end].iter().collect(),
                ranges,
            })
        };
        let em = span.value.as_deref().unwrap().parse::<u16>().unwrap();
        return Ok(format!(
            "{}<span class=\"inline-end\" style=\"margin-inline-end:{em}em\">{}</span>",
            fragment(0, span.start)?,
            fragment(span.start, len)?
        ));
    }
    if complex_inline_headings(&block.ranges) {
        let mut fallback = block.clone();
        for range in &mut fallback.ranges {
            if is_inline_heading(&range.kind) {
                range.kind = DecorationKind::Bold;
                range.value = None;
                range.side = None;
            }
        }
        return render_text_block(&fallback);
    }
    if let Some(rendered) = render_inline_headings(block, &chars) {
        return rendered;
    }
    if let Some(rendered) = render_warichu(block, &chars) {
        return rendered;
    }
    let mut rubies: Vec<&DecorationRange> = block
        .ranges
        .iter()
        .filter(|r| r.kind == DecorationKind::Ruby && r.start != r.end)
        .collect();
    rubies.sort_by_key(|r| (r.start, r.end, r.side.as_deref() == Some("left")));
    for pair in rubies.windows(2) {
        let opposed = pair[0].start == pair[1].start
            && pair[0].end == pair[1].end
            && (pair[0].side.as_deref() == Some("left"))
                != (pair[1].side.as_deref() == Some("left"));
        if pair[0].end > pair[1].start && !opposed {
            return Err(RenderError::OverlappingRuby {
                first_start: pair[0].start,
                first_end: pair[0].end,
                second_start: pair[1].start,
                second_end: pair[1].end,
            });
        }
    }
    let mut out = String::new();
    let mut cursor = 0;
    let mut groups: Vec<Vec<&DecorationRange>> = Vec::new();
    for ruby in rubies {
        if groups
            .last()
            .is_some_and(|group| group[0].start == ruby.start && group[0].end == ruby.end)
        {
            groups.last_mut().unwrap().push(ruby);
        } else {
            groups.push(vec![ruby]);
        }
    }
    for group in groups {
        let first = group[0];
        out.push_str(&render_decorated(
            &chars,
            &block.ranges,
            cursor,
            first.start,
            true,
        ));
        let mut base = render_decorated(&chars, &block.ranges, first.start, first.end, false);
        for ruby in group {
            if let Some(reading) = &ruby.value {
                let class = if ruby.side.as_deref() == Some("left") {
                    " class=\"ruby-under\""
                } else {
                    ""
                };
                base = format!(
                    "<ruby{class}>{base}<rt>{}</rt></ruby>",
                    escape_html(reading)
                );
            }
        }
        out.push_str(&base);
        out.push_str(&render_kunten_at(&block.ranges, first.end));
        cursor = first.end;
    }
    out.push_str(&render_decorated(&chars, &block.ranges, cursor, len, true));
    Ok(out)
}

fn render_kunten_at(ranges: &[DecorationRange], anchor: usize) -> String {
    let mut inner = String::new();
    for (kind, tag, class) in [
        (DecorationKind::Okurigana, "sup", "okurigana"),
        (DecorationKind::Kaeriten, "sub", "kaeriten"),
    ] {
        if let Some(range) = ranges.iter().find(|r| r.kind == kind && r.start == anchor) {
            inner.push_str(&format!(
                "<{tag} class=\"{class}\">{}</{tag}>",
                escape_html(range.value.as_deref().unwrap_or_default())
            ));
        }
    }
    if inner.is_empty() {
        inner
    } else {
        format!("<span class=\"kunten\">{inner}</span>")
    }
}
