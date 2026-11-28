//! 文書・装飾・資産と、単一行の解析結果のデータ型。
use crate::{metadata, notes, ParseDiagnostic};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WritingMode {
    #[default]
    VerticalRl,
    HorizontalTb,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DecorationKind {
    Link {
        target: String,
        label: String,
        external: bool,
        chapter: Option<usize>,
        source_byte_offset: usize,
    },
    NoteReference {
        id: String,
        number: usize,
        chapter: usize,
        reference: usize,
        source_byte_offset: usize,
    },
    /// One inline replacement character, with the original manuscript notation.
    GaijiImage {
        path: String,
        alt: String,
        source: String,
    },
    Ruby,
    /// Literal editorial annotation retained in the visible text.
    EditorialNote,
    /// One logical repeat mark, rendered as a two-em vertical glyph.
    IterationMark,
    InlineEndAligned,
    /// Zero-width annotation anchored after the preceding body character.
    Kaeriten,
    Okurigana,
    Warichu,
    RunInHeading,
    WindowHeading,
    Emphasis,
    Underline,
    Bold,
    Italic,
    TateChuYoko,
    Superscript,
    Subscript,
    Frame,
    Horizontal,
    Gothic,
    Large,
    Small,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DecorationRange {
    /// Unicode scalar-value offsets, half-open [start, end).
    /// Kaeriten/Okurigana instead use start == end to anchor after body text.
    pub start: usize,
    pub end: usize,
    pub kind: DecorationKind,
    #[serde(default)]
    pub value: Option<String>,
    #[serde(default)]
    pub side: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TextBlock {
    pub text: String,
    #[serde(default)]
    pub ranges: Vec<DecorationRange>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Chapter {
    pub id: String,
    pub title: String,
    pub blocks: Vec<Block>,
}

/// Structural content. Legacy 0.5.1 text blocks deserialize as paragraphs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum Block {
    Structured(StructuredBlock),
    Paragraph(TextBlock),
}

/// 行の始まり/終わりに沿う配置。縦組みでは start=上、end=下。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TextAlignment {
    Start,
    End,
    Center,
    Justify,
}
impl TextAlignment {
    pub(crate) fn css(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::End => "end",
            Self::Center => "center",
            Self::Justify => "justify",
        }
    }
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Start => "左揃え",
            Self::End => "右揃え",
            Self::Center => "中央揃え",
            Self::Justify => "両端揃え",
        }
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SeparatorStyle {
    Solid,
    Dashed,
    Dotted,
}
impl SeparatorStyle {
    pub(crate) fn css(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Dashed => "dashed",
            Self::Dotted => "dotted",
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum StructuredBlock {
    ReferenceTarget {
        id: String,
        source_byte_offset: usize,
    },
    TextAligned {
        alignment: TextAlignment,
        blocks: Vec<Block>,
    },
    Separator {
        style: SeparatorStyle,
        length_em: u16,
    },
    ParagraphLayout {
        first_em: u16,
        rest_em: u16,
        end_em: u16,
        measure_em: Option<u16>,
        blocks: Vec<Block>,
    },
    LineMeasure {
        em: u16,
        blocks: Vec<Block>,
    },
    Boxed {
        blocks: Vec<Block>,
    },
    Horizontal {
        blocks: Vec<Block>,
    },
    PageCentered {
        blocks: Vec<Block>,
    },
    GroundAligned {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        measure_em: Option<u16>,
        blocks: Vec<Block>,
    },
    EndAligned {
        em: u16,
        blocks: Vec<Block>,
    },
    HangingIndent {
        first_em: u16,
        rest_em: u16,
        blocks: Vec<Block>,
    },
    SectionStart {
        path: Vec<String>,
        anchor: String,
        image: Option<String>,
    },
    Heading {
        level: u8,
        content: TextBlock,
        /// 明示された開始/終了範囲。各行と元位置は保持し、目次/章分割で共有する。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        group: Option<usize>,
    },
    Caption {
        content: TextBlock,
    },
    CaptionGroup {
        blocks: Vec<Block>,
    },
    Table {
        header_row: bool,
        blocks: Vec<Block>,
    },
    TableRow {
        blocks: Vec<Block>,
    },
    List {
        ordered: bool,
        blocks: Vec<Block>,
    },
    BodyEnd,
    AfterText {
        blocks: Vec<Block>,
    },
    PageBreak,
    Indent {
        em: u16,
        blocks: Vec<Block>,
    },
    Illustration {
        path: String,
        alt: String,
        caption: Option<String>,
    },
}
impl From<TextBlock> for Block {
    fn from(text: TextBlock) -> Self {
        Self::Paragraph(text)
    }
}
impl From<StructuredBlock> for Block {
    fn from(block: StructuredBlock) -> Self {
        Self::Structured(block)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Book {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<notes::Note>,
    #[serde(default, skip_serializing_if = "metadata::Metadata::is_empty")]
    pub metadata: metadata::Metadata,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title_reading: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub creator_reading: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub publisher: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub title: String,
    #[serde(default)]
    pub creator: String,
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub identifier: String,
    #[serde(default)]
    pub chapters: Vec<Chapter>,
    #[serde(default)]
    pub writing_mode: WritingMode,
}
impl Default for Book {
    fn default() -> Self {
        Self {
            notes: Vec::new(),
            metadata: metadata::Metadata::default(),
            title: "Untitled".into(),
            creator: String::new(),
            language: "ja".into(),
            identifier: "urn:soraepub:unassigned".into(),
            chapters: vec![],
            writing_mode: WritingMode::VerticalRl,
            title_reading: String::new(),
            creator_reading: String::new(),
            publisher: String::new(),
            date: String::new(),
            description: String::new(),
        }
    }
}

/// Binary resource stored under OEBPS/images/. Paths are relative to that folder.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EpubAsset {
    pub path: String,
    pub media_type: String,
    pub data: Vec<u8>,
    #[serde(default)]
    pub cover: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ParsedAozoraBlock {
    pub block: TextBlock,
    pub diagnostics: Vec<ParseDiagnostic>,
}
