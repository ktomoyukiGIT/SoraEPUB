//! SoraEPUB core: overlap-safe inline ranges, HTML preview, EPUB 3 packaging.
mod accents;
pub mod app;
mod chapter_files;
pub mod colophon;
mod diagnostics;
mod epub;
mod illustrations;
mod jisx0213;
pub mod links;
pub mod metadata;
mod metadata_accessibility;
mod model;
pub mod navigation;
pub mod notes;
mod parser;
mod render;

pub use diagnostics::{ParseDiagnostic, RenderError};
pub use epub::{export_epub, export_epub_with_assets};
pub use model::{
    Block, Book, Chapter, DecorationKind, DecorationRange, EpubAsset, ParsedAozoraBlock,
    SeparatorStyle, StructuredBlock, TextAlignment, TextBlock, WritingMode,
};
pub use parser::{import_aozora_text, import_aozora_with_lines, parse_aozora_line};
pub use render::{
    render_block, render_book_xhtml, render_chapter_xhtml, render_image_figure, render_text_block,
    BOOK_CSS,
};

#[cfg(test)]
mod tests;
