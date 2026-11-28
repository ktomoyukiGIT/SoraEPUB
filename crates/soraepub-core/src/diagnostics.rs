//! 原稿位置付きの解析診断と、描画・出力エラー。
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RenderError {
    #[error("表は列数のそろった行と、1行1セルの本文で指定してください")]
    InvalidTable,
    #[error("リストは空白以外の項目を含む1階層の段落で指定してください")]
    InvalidList,
    #[error("{0}")]
    InvalidMetadata(String),
    #[error("invalid inline end-aligned range or margin")]
    InvalidInlineEndAligned,
    #[error("invalid iteration mark range or character")]
    InvalidIterationMark,
    #[error("invalid kunten anchor or value")]
    InvalidKunten,
    #[error("invalid inline gaiji image range or metadata")]
    InvalidGaijiImage,
    #[error("line measure must be greater than zero")]
    InvalidLineMeasure,
    #[error("range {start}..{end} is outside text length {len}")]
    InvalidRange {
        start: usize,
        end: usize,
        len: usize,
    },
    #[error("ruby ranges overlap: {first_start}..{first_end} and {second_start}..{second_end}")]
    OverlappingRuby {
        first_start: usize,
        first_end: usize,
        second_start: usize,
        second_end: usize,
    },
    #[error("invalid EPUB asset path: {0}")]
    InvalidAssetPath(String),
    #[error("duplicate EPUB asset path: {0}")]
    DuplicateAssetPath(String),
    #[error("invalid heading level: {0} (expected 2..=6)")]
    InvalidHeadingLevel(u8),
    #[error("missing illustration asset: {0}")]
    MissingAsset(String),
    #[error("EPUB archive error: {0}")]
    Archive(String),
}

/// A diagnostic in UTF-8 byte offsets of the original Aozora input line.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ParseDiagnostic {
    pub byte_offset: usize,
    pub message: String,
}
