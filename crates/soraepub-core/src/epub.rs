//! EPUB資産の照合、章ファイル/目次/背の組立てとZIP出力。
use crate::render::{document_xhtml_anchored, escape_html};
use crate::*;
use std::io::{Cursor, Write};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

pub(crate) fn valid_asset_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && path.split('/').all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        })
}

/// Current UTC modification time as required by the EPUB package metadata.
/// The civil-date conversion uses whole days since the Unix epoch and avoids
/// external time libraries so it can work in desktop and CLI builds.
fn epub_modified_utc() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let days = (seconds / 86_400) as i64;
    let sec = seconds % 86_400;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        year,
        month,
        day,
        sec / 3600,
        sec / 60 % 60,
        sec % 60
    )
}

fn toc_html(nodes: &[navigation::NavigationNode]) -> String {
    nodes
        .iter()
        .map(|node| {
            let children = if node.children.is_empty() {
                String::new()
            } else {
                format!("<ol>{}</ol>", toc_html(&node.children))
            };
            format!(
                "<li><a href=\"{}\">{}</a>{children}</li>",
                escape_html(node.href.as_deref().unwrap_or("")),
                escape_html(&node.title)
            )
        })
        .collect()
}

/// Build a minimal EPUB 3 archive. `mimetype` is first and uncompressed as required.
pub fn export_epub(book: &Book) -> Result<Vec<u8>, RenderError> {
    export_epub_with_assets(book, &[])
}

/// Export EPUB 3 with separately managed image resources and optional cover image.
/// Cover image resources are declared with the EPUB 3 `cover-image` property.
pub fn export_epub_with_assets(book: &Book, assets: &[EpubAsset]) -> Result<Vec<u8>, RenderError> {
    crate::render::validate_tables(book)?;
    crate::links::validate(book)?;
    notes::validate(book)?;
    book.metadata.validate()?;
    let export_book = notes::for_export(book);
    let book = export_book.as_ref();
    notes::validate(book)?;
    let mut seen = std::collections::HashSet::new();
    let mut cover_count = 0;
    for asset in assets {
        if !valid_asset_path(&asset.path) {
            return Err(RenderError::InvalidAssetPath(asset.path.clone()));
        }
        if !seen.insert(asset.path.clone()) {
            return Err(RenderError::DuplicateAssetPath(asset.path.clone()));
        }
        if asset.cover {
            cover_count += 1;
        }
    }
    if cover_count > 1 {
        return Err(RenderError::Archive("multiple cover images".into()));
    }
    fn validate_images(
        blocks: &[Block],
        assets: &std::collections::HashSet<String>,
    ) -> Result<(), RenderError> {
        for block in blocks {
            match block {
                Block::Paragraph(content)
                | Block::Structured(StructuredBlock::Heading { content, .. })
                | Block::Structured(StructuredBlock::Caption { content }) => {
                    for range in &content.ranges {
                        if let DecorationKind::GaijiImage { path, .. } = &range.kind {
                            if !assets.contains(path) {
                                return Err(RenderError::MissingAsset(path.clone()));
                            }
                        }
                    }
                }
                Block::Structured(
                    StructuredBlock::Illustration { path, .. }
                    | StructuredBlock::SectionStart {
                        image: Some(path), ..
                    },
                ) => {
                    if !valid_asset_path(path) {
                        return Err(RenderError::InvalidAssetPath(path.clone()));
                    }
                    if !assets.contains(path) {
                        return Err(RenderError::MissingAsset(path.clone()));
                    }
                }
                Block::Structured(StructuredBlock::List { blocks, .. }) => {
                    crate::render::validate_list(blocks)?;
                    validate_images(blocks, assets)?;
                }
                Block::Structured(
                    StructuredBlock::AfterText { blocks }
                    | StructuredBlock::CaptionGroup { blocks }
                    | StructuredBlock::Table { blocks, .. }
                    | StructuredBlock::TableRow { blocks }
                    | StructuredBlock::ParagraphLayout { blocks, .. }
                    | StructuredBlock::LineMeasure { blocks, .. }
                    | StructuredBlock::Boxed { blocks }
                    | StructuredBlock::Horizontal { blocks }
                    | StructuredBlock::PageCentered { blocks }
                    | StructuredBlock::TextAligned { blocks, .. }
                    | StructuredBlock::GroundAligned { blocks, .. }
                    | StructuredBlock::Indent { blocks, .. }
                    | StructuredBlock::EndAligned { blocks, .. }
                    | StructuredBlock::HangingIndent { blocks, .. },
                ) => validate_images(blocks, assets)?,
                _ => {}
            }
        }
        Ok(())
    }
    for chapter in &book.chapters {
        validate_images(&chapter.blocks, &seen)?;
    }
    let cursor = Cursor::new(Vec::new());
    let mut zip = ZipWriter::new(cursor);
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zip.start_file("mimetype", stored)
        .map_err(|e| RenderError::Archive(e.to_string()))?;
    zip.write_all(b"application/epub+zip")
        .map_err(|e| RenderError::Archive(e.to_string()))?;
    zip.start_file("META-INF/container.xml", deflated)
        .map_err(|e| RenderError::Archive(e.to_string()))?;
    zip.write_all(br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/package.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#).map_err(|e| RenderError::Archive(e.to_string()))?;
    zip.start_file("OEBPS/styles/book.css", deflated)
        .map_err(|e| RenderError::Archive(e.to_string()))?;
    zip.write_all(BOOK_CSS.as_bytes())
        .map_err(|e| RenderError::Archive(e.to_string()))?;
    let mut manifest = String::new();
    let mut spine = String::new();
    let mut nav = String::new();
    let mut documents = Vec::new();
    let mut locations = std::collections::HashMap::new();
    for (i, ch) in book.chapters.iter().enumerate() {
        let base = format!("chapter{}.xhtml", i + 1);
        let sections = if book.metadata.split_at_large_headings {
            chapter_files::split(&ch.blocks)
        } else {
            vec![chapter_files::Section {
                title: None,
                blocks: ch.blocks.clone(),
            }]
        };
        let mut titles = Vec::new();
        let mut parts = Vec::new();
        for section in sections {
            let pages = illustrations::pages(&section.blocks)?;
            titles.extend(std::iter::repeat_n(
                section.title.unwrap_or_else(|| ch.title.clone()),
                pages.len(),
            ));
            parts.extend(pages);
        }
        let notes = notes::render(book, i)?;
        if !notes.is_empty() {
            if let Some(last) = parts.last_mut().filter(|p| !p.image) {
                last.body.push_str(&notes);
            } else {
                parts.push(illustrations::Page {
                    image: false,
                    body: notes,
                });
            }
        }
        if parts.is_empty() {
            parts.push(illustrations::Page {
                image: false,
                body: String::new(),
            });
        }
        // 章全体で一度だけ見出しを採番。印はエスケープ済み原稿から生じない。
        let marked = parts
            .iter()
            .map(|p| p.body.as_str())
            .collect::<Vec<_>>()
            .join("<!--sora-part-->");
        let marked = if book.metadata.split_at_large_headings {
            navigation::anchor_html_with_large(&marked)
        } else {
            navigation::anchor_html(&marked)
        };
        let bodies: Vec<_> = marked.split("<!--sora-part-->").collect();
        for (j, (part, body)) in parts.iter().zip(bodies).enumerate() {
            let file = if j == 0 {
                base.clone()
            } else {
                format!("chapter{}-part{}.xhtml", i + 1, j + 1)
            };
            for id in illustrations::ids(body) {
                locations.insert(format!("{base}#{id}"), file.clone());
            }
            let image_body = if part.image {
                format!("<div class=\"illustration-page\">{body}</div>\n")
            } else {
                body.into()
            };
            documents.push((
                file,
                titles.get(j).cloned().unwrap_or_else(|| ch.title.clone()),
                image_body,
                if part.image {
                    WritingMode::HorizontalTb
                } else {
                    book.writing_mode
                },
                part.image,
            ));
        }
        let href = format!("text/{base}");
        let nodes = navigation::chapter_nodes_with_large(
            &ch.blocks,
            &href,
            &mut 0,
            book.metadata.split_at_large_headings,
        );
        if nodes.is_empty() {
            nav.push_str(&format!(
                "<li><a href=\"{href}\">{}</a></li>",
                escape_html(if ch.title.trim().is_empty() {
                    "本文"
                } else {
                    &ch.title
                })
            ));
        } else {
            nav.push_str(&toc_html(&nodes));
        }
    }
    nav = illustrations::rewrite_links(&nav, &locations, true);
    for (file, title, body, mode, image) in &documents {
        let id = file.trim_end_matches(".xhtml");
        let href = format!("text/{file}");
        let body = illustrations::rewrite_links(body, &locations, false);
        let xhtml = document_xhtml_anchored(title, &body, *mode, metadata::language(book), *image);
        zip.start_file(format!("OEBPS/{href}"), deflated)
            .map_err(|e| RenderError::Archive(e.to_string()))?;
        zip.write_all(xhtml.as_bytes())
            .map_err(|e| RenderError::Archive(e.to_string()))?;
        manifest.push_str(&format!(
            "<item id=\"{id}\" href=\"{href}\" media-type=\"application/xhtml+xml\"/>"
        ));
        spine.push_str(&format!("<itemref idref=\"{id}\"/>"));
    }
    if book.metadata.colophon.enabled {
        zip.start_file("OEBPS/text/colophon.xhtml", deflated)
            .map_err(|e| RenderError::Archive(e.to_string()))?;
        zip.write_all(colophon::document(book)?.as_bytes())
            .map_err(|e| RenderError::Archive(e.to_string()))?;
        manifest.push_str("<item id=\"generated-colophon\" href=\"text/colophon.xhtml\" media-type=\"application/xhtml+xml\"/>");
        spine.push_str("<itemref idref=\"generated-colophon\"/>");
        if book.metadata.colophon.toc {
            nav.push_str(&format!(
                "<li><a href=\"text/colophon.xhtml\">{}</a></li>",
                escape_html(book.metadata.colophon.heading.trim())
            ));
        }
    }
    for (i, asset) in assets.iter().enumerate() {
        zip.start_file(format!("OEBPS/images/{}", asset.path), deflated)
            .map_err(|e| RenderError::Archive(e.to_string()))?;
        zip.write_all(&asset.data)
            .map_err(|e| RenderError::Archive(e.to_string()))?;
        let properties = if asset.cover {
            " properties=\"cover-image\""
        } else {
            ""
        };
        manifest.push_str(&format!(
            "<item id=\"image{}\" href=\"images/{}\" media-type=\"{}\"{}/>",
            i + 1,
            asset.path,
            escape_html(&asset.media_type),
            properties
        ));
    }
    zip.start_file("OEBPS/nav.xhtml", deflated)
        .map_err(|e| RenderError::Archive(e.to_string()))?;
    zip.write_all(format!("<?xml version=\"1.0\"?><html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" xml:lang=\"{}\" lang=\"{}\"><head><title>目次</title></head><body><nav epub:type=\"toc\" role=\"doc-toc\"><h1>目次</h1><ol>{}</ol></nav></body></html>", escape_html(metadata::language(book)), escape_html(metadata::language(book)), nav).as_bytes()).map_err(|e| RenderError::Archive(e.to_string()))?;
    manifest.push_str("<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/><item id=\"css\" href=\"styles/book.css\" media-type=\"text/css\"/>");
    zip.start_file("OEBPS/package.opf", deflated)
        .map_err(|e| RenderError::Archive(e.to_string()))?;
    // Required metadata must be non-empty; optional unknown authors are omitted.
    let title = if book.title.trim().is_empty() {
        "無題"
    } else {
        &book.title
    };
    let identifier = if book.identifier.trim().is_empty() {
        "urn:soraepub:unassigned"
    } else {
        &book.identifier
    };
    book.metadata.validate()?;
    let creator = metadata::opf(book);
    let opf = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?><package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"bookid\" xml:lang=\"{}\"><metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:identifier id=\"bookid\">{}</dc:identifier><dc:title id=\"title\">{}</dc:title>{}<meta property=\"dcterms:modified\">{}</meta></metadata><manifest>{}</manifest><spine page-progression-direction=\"{}\">{}</spine></package>", escape_html(metadata::language(book)), escape_html(identifier), escape_html(title), creator, epub_modified_utc(), manifest, if book.writing_mode == WritingMode::VerticalRl {"rtl"} else {"ltr"}, spine);
    zip.write_all(opf.as_bytes())
        .map_err(|e| RenderError::Archive(e.to_string()))?;
    zip.finish()
        .map(|c| c.into_inner())
        .map_err(|e| RenderError::Archive(e.to_string()))
}
