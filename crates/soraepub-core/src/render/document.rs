//! 章・本全体のXHTML、文書の枠と章末の注・奥付。
use super::{escape_html, render_chapter_blocks, validate_tables};
use crate::{
    chapter_files, colophon, illustrations, metadata, navigation, notes, Book, Chapter,
    RenderError, WritingMode,
};

pub fn render_chapter_xhtml(chapter: &Chapter, mode: WritingMode) -> Result<String, RenderError> {
    let pages = illustrations::pages(&chapter.blocks)?;
    let mode = if pages.len() == 1 && pages[0].image {
        WritingMode::HorizontalTb
    } else {
        mode
    };
    let body = render_chapter_blocks(&chapter.blocks)?;
    let body = navigation::anchor_html(&body);
    Ok(document_xhtml_anchored(
        &chapter.title,
        &body,
        mode,
        "ja",
        pages.len() == 1 && pages[0].image,
    ))
}
pub(crate) fn document_xhtml(title: &str, body: &str, mode: WritingMode, language: &str) -> String {
    let body = navigation::anchor_html(body);
    document_xhtml_anchored(title, &body, mode, language, false)
}
pub(crate) fn document_xhtml_anchored(
    title: &str,
    body: &str,
    mode: WritingMode,
    language: &str,
    image: bool,
) -> String {
    let writing = match mode {
        WritingMode::VerticalRl => "vertical-rl",
        WritingMode::HorizontalTb => "horizontal-tb",
    };
    let image_class = if image { " image-document" } else { "" };
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" xml:lang=\"{}\" lang=\"{}\" class=\"{writing}\"><head><title>{}</title><link rel=\"stylesheet\" type=\"text/css\" href=\"../styles/book.css\" /></head><body class=\"{}{image_class}\"><section epub:type=\"chapter\" role=\"doc-chapter\">{}</section></body></html>", escape_html(language),escape_html(language),escape_html(if title.trim().is_empty() { "本文" } else { title }), writing, body)
}

/// 全章を連続表示するGUI用XHTML。ブロック順はEPUBと共通。
pub fn render_book_xhtml(book: &Book) -> Result<String, RenderError> {
    validate_tables(book)?;
    crate::links::validate(book)?;
    notes::validate(book)?;
    book.metadata.validate()?;
    let mut body = String::new();
    for (i, c) in book.chapters.iter().enumerate() {
        body.push_str(&if book.metadata.split_at_large_headings {
            chapter_files::preview(&c.blocks)?
        } else {
            render_chapter_blocks(&c.blocks)?
        });
        body.push_str(&notes::render(book, i)?);
    }
    body.push_str(&colophon::render(book)?);
    for i in 0..book.chapters.len() {
        body = body.replace(&format!("href=\"chapter{}.xhtml#", i + 1), "href=\"#");
    }
    if book.metadata.split_at_large_headings {
        let body = navigation::anchor_html_with_large(&body);
        Ok(document_xhtml_anchored(
            &book.title,
            &body,
            book.writing_mode,
            metadata::language(book),
            false,
        ))
    } else {
        Ok(document_xhtml(
            &book.title,
            &body,
            book.writing_mode,
            metadata::language(book),
        ))
    }
}
