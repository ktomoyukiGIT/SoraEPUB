//! 文書モデルからXHTMLへの描画と共通スタイル。
/// 採番した数字だけを囲み、原稿の半角数字とは別に組方向を扱う。
pub(crate) fn automatic_number(number: usize) -> String {
    let compact = if number < 1000 {
        " auto-number-tcy"
    } else {
        ""
    };
    format!("<span class=\"auto-number{compact}\">{number}</span>")
}

mod blocks;
mod document;
mod inline;

pub use blocks::{render_block, render_image_figure};
pub(crate) use blocks::{render_chapter_blocks, validate_list, validate_table, validate_tables};
pub(crate) use document::{document_xhtml, document_xhtml_anchored};
pub use document::{render_book_xhtml, render_chapter_xhtml};
pub use inline::render_text_block;
pub(crate) use inline::{
    complex_inline_headings, complex_warichu, inline_heading_level, is_inline_heading,
};

pub(crate) fn xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..='\u{10ffff}')
}

pub(crate) fn escape_html(s: &str) -> String {
    s.chars()
        .map(|c| if xml_char(c) { c } else { '\u{fffd}' })
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub const BOOK_CSS: &str = include_str!("book.css");
