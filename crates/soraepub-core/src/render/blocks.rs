//! 段落・見出し・表・リスト・配置・図版の検証と描画。
use super::{automatic_number, escape_html, render_text_block};
use crate::epub::valid_asset_path;
use crate::{
    illustrations, notes, Block, Book, DecorationKind, RenderError, StructuredBlock, TextBlock,
};

pub(crate) fn validate_table(header_row: bool, blocks: &[Block]) -> Result<(), RenderError> {
    let mut columns = None;
    let mut nonblank = false;
    if blocks.is_empty() || header_row && blocks.len() < 2 {
        return Err(RenderError::InvalidTable);
    }
    for (i, row) in blocks.iter().enumerate() {
        let Block::Structured(StructuredBlock::TableRow { blocks: cells }) = row else {
            return Err(RenderError::InvalidTable);
        };
        if cells.is_empty() || columns.is_some_and(|n| n != cells.len()) {
            return Err(RenderError::InvalidTable);
        }
        columns = Some(cells.len());
        let mut row_nonblank = false;
        for cell in cells {
            let Block::Paragraph(t) = cell else {
                return Err(RenderError::InvalidTable);
            };
            if t.text.contains(['\n', '\r', '\t']) {
                return Err(RenderError::InvalidTable);
            }
            row_nonblank |= !t.text.trim().is_empty();
        }
        if header_row && i == 0 && !row_nonblank {
            return Err(RenderError::InvalidTable);
        }
        nonblank |= row_nonblank && (!header_row || i > 0);
    }
    if nonblank {
        Ok(())
    } else {
        Err(RenderError::InvalidTable)
    }
}
pub(crate) fn validate_tables(book: &Book) -> Result<(), RenderError> {
    fn visit(blocks: &mut [Block]) -> Result<(), RenderError> {
        for block in blocks {
            match block {
                Block::Structured(StructuredBlock::Table { header_row, blocks }) => {
                    validate_table(*header_row, blocks)?
                }
                Block::Structured(StructuredBlock::TableRow { .. }) => {
                    return Err(RenderError::InvalidTable)
                }
                _ => {
                    if let Some(inner) = crate::illustrations::children_mut(block) {
                        visit(inner)?
                    }
                }
            }
        }
        Ok(())
    }
    for chapter in &book.chapters {
        visit(&mut chapter.blocks.clone())?;
    }
    Ok(())
}

pub(crate) fn validate_list(blocks: &[Block]) -> Result<(), RenderError> {
    if blocks.iter().all(|b| matches!(b, Block::Paragraph(_)))
        && blocks
            .iter()
            .any(|b| matches!(b,Block::Paragraph(p) if !p.text.trim().is_empty()))
    {
        Ok(())
    } else {
        Err(RenderError::InvalidList)
    }
}

/// Shared XHTML renderer for preview and EPUB chapter bodies.
pub fn render_block(block: &Block) -> Result<String, RenderError> {
    Ok(match block {
        Block::Structured(StructuredBlock::ReferenceTarget { id, .. }) => {
            if !notes::valid_id(id) {
                return Err(RenderError::InvalidMetadata("参照先IDが不正です".into()));
            }
            format!("<div class=\"section-start reference-target\" id=\"xref-{id}\"></div>")
        }
        Block::Structured(StructuredBlock::SectionStart {
            path,
            anchor,
            image,
        }) => {
            let anchor = escape_html(anchor);
            if let Some(image) = image {
                render_image_figure(image, &path.join("／"), None)?.replacen("<figure>", &format!("<figure id=\"{anchor}\" class=\"chapter-title-page\" epub:type=\"titlepage\">"), 1)
            } else {
                format!("<div id=\"{anchor}\" class=\"section-start\"></div>\n")
            }
        }
        Block::Paragraph(text) => format!(
            "<p{}>{}</p>\n",
            paragraph_class(text),
            render_text_block(text)?
        ),
        Block::Structured(StructuredBlock::Heading { level, content, .. }) => {
            if !(2..=6).contains(level) {
                return Err(RenderError::InvalidHeadingLevel(*level));
            }
            format!(
                "<h{level}{}>{}</h{level}>\n",
                paragraph_class(content),
                render_text_block(content)?
            )
        }
        Block::Structured(StructuredBlock::Table { header_row, blocks }) => {
            validate_table(*header_row, blocks)?;
            let mut body = String::new();
            for (i, row) in blocks.iter().enumerate() {
                if *header_row && i == 0 {
                    body.push_str("<thead>")
                } else if i == usize::from(*header_row) {
                    body.push_str("<tbody>")
                }
                let Block::Structured(StructuredBlock::TableRow { blocks: cells }) = row else {
                    unreachable!()
                };
                body.push_str("<tr>");
                let (tag, scope) = if *header_row && i == 0 {
                    ("th", " scope=\"col\"")
                } else {
                    ("td", "")
                };
                for cell in cells {
                    body.push_str(&format!("<{tag}{scope}>{}</{tag}>", render_block(cell)?));
                }
                body.push_str("</tr>");
                if *header_row && i == 0 {
                    body.push_str("</thead>")
                }
            }
            body.push_str("</tbody>");
            format!("<div class=\"table-block\"><table class=\"sora-table\">{body}</table></div>\n")
        }
        Block::Structured(StructuredBlock::TableRow { .. }) => {
            return Err(RenderError::InvalidTable)
        }
        Block::Structured(StructuredBlock::List { ordered, blocks }) => {
            validate_list(blocks)?;
            let tag = if *ordered { "ol" } else { "ul" };
            let mut body = String::new();
            let mut number = 0;
            for block in blocks {
                let Block::Paragraph(content) = block else {
                    unreachable!()
                };
                let gap = content.text.trim().is_empty();
                if !gap {
                    number += 1;
                }
                let value = if *ordered {
                    format!(" value=\"{number}\"")
                } else {
                    String::new()
                };
                let attributes = if gap {
                    " class=\"list-gap\" aria-hidden=\"true\""
                } else {
                    ""
                };
                let marker = if *ordered && !gap {
                    format!(
                        "<span class=\"list-marker\" aria-hidden=\"true\">{}<span class=\"list-marker-period\">．</span></span>",
                        automatic_number(number)
                    )
                } else {
                    String::new()
                };
                body.push_str(&format!(
                    "<li{value}{attributes}>{marker}{}</li>\n",
                    render_block(block)?
                ));
            }
            let attributes = if *ordered {
                let digits = number.to_string().len();
                let space = if number < 1000 {
                    "2.5em".into()
                } else {
                    format!("{}.5em", digits + 1)
                };
                format!(" role=\"list\" style=\"--list-marker-space:{space};--list-number-digits:{digits}\"")
            } else {
                String::new()
            };
            format!("<{tag} class=\"sora-list\"{attributes}>{body}</{tag}>\n")
        }
        Block::Structured(StructuredBlock::CaptionGroup { blocks }) => {
            format!(
                "<div class=\"caption-group\">{}</div>\n",
                blocks
                    .iter()
                    .map(render_block)
                    .collect::<Result<String, _>>()?
            )
        }
        Block::Structured(StructuredBlock::Caption { content }) => {
            format!("<p class=\"caption\">{}</p>\n", render_text_block(content)?)
        }
        Block::Structured(StructuredBlock::BodyEnd) => "<p class=\"body-end\"></p>\n".into(),
        Block::Structured(StructuredBlock::AfterText { blocks }) => {
            format!(
                "<div class=\"after-text\">{}</div>\n",
                blocks
                    .iter()
                    .map(render_block)
                    .collect::<Result<String, _>>()?
            )
        }
        Block::Structured(StructuredBlock::TextAligned { alignment, blocks }) => {
            let body = blocks
                .iter()
                .map(render_block)
                .collect::<Result<String, _>>()?;
            format!(
                "<div class=\"text-aligned\" style=\"text-align:{}\">{body}</div>\n",
                alignment.css()
            )
        }
        Block::Structured(StructuredBlock::Separator { style, length_em }) => {
            if *length_em == 0 {
                return Err(RenderError::InvalidLineMeasure);
            }
            format!(
                "<hr class=\"separator separator-{}\" style=\"inline-size:{length_em}em\" />\n",
                style.css()
            )
        }
        Block::Structured(StructuredBlock::PageBreak) => {
            "<div class=\"page-break\"></div>\n".into()
        }
        Block::Structured(StructuredBlock::ParagraphLayout {
            first_em,
            rest_em,
            end_em,
            measure_em,
            blocks,
        }) => {
            if *measure_em == Some(0) {
                return Err(RenderError::InvalidLineMeasure);
            }
            let body = blocks
                .iter()
                .map(render_block)
                .collect::<Result<Vec<_>, _>>()?
                .join("");
            let delta = i32::from(*first_em) - i32::from(*rest_em);
            let measure = measure_em.map_or(String::new(), |em| {
                format!(
                    ";inline-size:{}em",
                    u32::from(em) + u32::from(*rest_em) + u32::from(*end_em)
                )
            });
            format!("<div class=\"paragraph-layout\" style=\"padding-inline-start:{rest_em}em;padding-inline-end:{end_em}em;--first-indent:{delta}em{measure}\">{body}</div>\n")
        }
        Block::Structured(StructuredBlock::LineMeasure { em, blocks }) => {
            if *em == 0 {
                return Err(RenderError::InvalidLineMeasure);
            }
            let body = blocks
                .iter()
                .map(render_block)
                .collect::<Result<Vec<_>, _>>()?
                .join("");
            format!("<div class=\"line-measure\" style=\"inline-size:{em}em\">{body}</div>\n")
        }
        Block::Structured(StructuredBlock::Boxed { blocks }) => {
            let body = blocks
                .iter()
                .map(render_block)
                .collect::<Result<Vec<_>, _>>()?
                .join("");
            format!("<div class=\"boxed-block\">{body}</div>\n")
        }
        Block::Structured(StructuredBlock::Horizontal { blocks }) => {
            let body = blocks
                .iter()
                .map(render_block)
                .collect::<Result<Vec<_>, _>>()?
                .join("");
            format!("<div class=\"horizontal-block\">{body}</div>\n")
        }
        Block::Structured(StructuredBlock::PageCentered { blocks }) => {
            let body = blocks
                .iter()
                .map(render_block)
                .collect::<Result<Vec<_>, _>>()?
                .join("");
            format!("<div class=\"page-centered\"><div class=\"page-centered-content\">{body}</div></div>\n")
        }
        Block::Structured(StructuredBlock::GroundAligned { blocks, measure_em }) => {
            let measure = *measure_em;
            let children = blocks;
            let body = children
                .iter()
                .map(render_block)
                .collect::<Result<Vec<_>, _>>()?
                .join("");
            let style = measure
                .map(|em| format!(" style=\"max-inline-size:min({em}em,calc(100% - 2em))\""))
                .unwrap_or_default();
            format!("<div class=\"ground-aligned\"><div class=\"ground-aligned-content\"{style}>{body}</div></div>\n")
        }
        Block::Structured(StructuredBlock::EndAligned { em, blocks }) => {
            let body = blocks
                .iter()
                .map(render_block)
                .collect::<Result<Vec<_>, _>>()?
                .join("");
            format!("<div class=\"end-aligned\" style=\"padding-inline-end:{em}em\">{body}</div>\n")
        }
        Block::Structured(StructuredBlock::HangingIndent {
            first_em,
            rest_em,
            blocks,
        }) => {
            let body = blocks
                .iter()
                .map(render_block)
                .collect::<Result<Vec<_>, _>>()?
                .join("");
            let delta = i32::from(*first_em) - i32::from(*rest_em);
            format!("<div class=\"hanging-indent\" style=\"padding-inline-start:{rest_em}em;--first-indent:{delta}em\">{body}</div>\n")
        }
        Block::Structured(StructuredBlock::Indent { em, blocks }) => {
            let mut body = String::new();
            for child in blocks {
                body.push_str(&render_block(child)?);
            }
            format!("<div class=\"indent\" style=\"margin-inline-start:{em}em\">{body}</div>\n")
        }
        Block::Structured(StructuredBlock::Illustration { path, alt, caption }) => {
            render_image_figure(path, alt, caption.as_deref())?
        }
    })
}

// 原稿/Bookは維持し、通常の挿絵を独立した図版ページへ出す。
pub(crate) fn render_chapter_blocks(blocks: &[Block]) -> Result<String, RenderError> {
    illustrations::preview(blocks)
}

fn paragraph_class(block: &TextBlock) -> &'static str {
    let end = block
        .ranges
        .iter()
        .any(|r| r.kind == DecorationKind::InlineEndAligned);
    let window = block
        .ranges
        .iter()
        .any(|r| r.kind == DecorationKind::WindowHeading && r.start < r.end)
        && !super::inline::complex_inline_headings(&block.ranges);
    match (end, window) {
        (true, true) => " class=\"has-inline-end has-window-heading\"",
        (true, false) => " class=\"has-inline-end\"",
        (false, true) => " class=\"has-window-heading\"",
        (false, false) => "",
    }
}

/// XHTML image markup shared by the structural block renderer.
/// The path must correspond to an EPUB asset (relative to OEBPS/images/).
pub fn render_image_figure(
    path: &str,
    alt: &str,
    caption: Option<&str>,
) -> Result<String, RenderError> {
    if !valid_asset_path(path) {
        return Err(RenderError::InvalidAssetPath(path.into()));
    }
    let mut result = format!(
        "<figure><img src=\"../images/{}\" alt=\"{}\"/>",
        path,
        escape_html(alt)
    );
    if let Some(caption) = caption {
        result.push_str("<figcaption>");
        result.push_str(
            &caption
                .split('\n')
                .map(escape_html)
                .collect::<Vec<_>>()
                .join("<br />"),
        );
        result.push_str("</figcaption>");
    }
    result.push_str("</figure>");
    Ok(result)
}
