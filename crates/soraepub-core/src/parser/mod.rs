//! 青空文庫原稿の解析。原注記と元位置を保ち、文書モデルへ変換する。
mod block_notes;
mod document;
mod inline;
mod inline_scopes;
mod layout;
mod source;
use crate::epub::valid_asset_path;
use crate::render::{complex_inline_headings, complex_warichu, is_inline_heading, xml_char};
use crate::*;
pub(crate) use block_notes::illustration;
use block_notes::{caption_content, section_note, separator_note};
pub(crate) use document::import_aozora_with_locations;
pub use document::{import_aozora_text, import_aozora_with_lines};
pub use inline::parse_aozora_line;
pub(crate) use inline::{
    annotation_end, image_gaiji, is_kunten, kunten_parent, parse_inline, parse_inline_traced,
    range_intersects, valid_gaiji_path, valid_kunten_value, InlineSourceSpan,
};
use layout::{
    close_page_center, explicitly_paired_layout_starts, layout_note, leading_line_layout, Layout,
};
use source::source_parts;

fn aozora_number(text: &str) -> Option<u16> {
    text.chars()
        .map(|c| match c {
            '０'..='９' => char::from_u32(c as u32 - '０' as u32 + '0' as u32).unwrap(),
            _ => c,
        })
        .collect::<String>()
        .parse()
        .ok()
}
fn heading_level(name: &str) -> Option<u8> {
    match name {
        "大見出し" => Some(2),
        "中見出し" => Some(3),
        "小見出し" => Some(4),
        _ => None,
    }
}
