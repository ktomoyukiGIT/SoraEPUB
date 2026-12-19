//! 書誌から生成する任意の奥付。原稿の解析/書き換えとは独立する。
use crate::render::{document_xhtml, escape_html, xml_char};
use crate::*;
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    #[default]
    Horizontal,
    SameAsBody,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Fields {
    pub title: bool,
    pub people: bool,
    pub publisher: bool,
    pub date: bool,
    pub rights: bool,
    pub series: bool,
    pub source: bool,
    pub relations: bool,
    pub identifiers: bool,
}
impl Default for Fields {
    fn default() -> Self {
        Self {
            title: true,
            people: true,
            publisher: true,
            date: true,
            rights: true,
            series: false,
            source: false,
            relations: false,
            identifiers: false,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub heading: String,
    pub direction: Direction,
    pub toc: bool,
    pub fields: Fields,
    pub edition: String,
    pub additional: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            heading: "奥付".into(),
            direction: Direction::Horizontal,
            toc: true,
            fields: Fields::default(),
            edition: String::new(),
            additional: String::new(),
        }
    }
}
impl Settings {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<(), RenderError> {
        if self.enabled && self.heading.trim().is_empty() {
            return Err(RenderError::InvalidMetadata(
                "奥付の見出しを入力してください".into(),
            ));
        }
        for text in [&self.heading, &self.edition, &self.additional] {
            if !text.chars().all(xml_char) {
                return Err(RenderError::InvalidMetadata(
                    "奥付に使用できない制御文字があります".into(),
                ));
            }
        }
        Ok(())
    }
}
fn push(lines: &mut Vec<String>, value: &str) {
    if !value.trim().is_empty() {
        lines.push(value.trim().to_owned())
    }
}
pub fn entries(book: &Book) -> Vec<String> {
    let m = &book.metadata;
    let c = &m.colophon;
    let f = &c.fields;
    let mut lines = Vec::new();
    if f.title {
        push(&mut lines, &book.title);
        push(&mut lines, &m.subtitle)
    }
    if f.people {
        if m.people.is_empty() {
            if !book.creator.trim().is_empty() {
                push(&mut lines, &format!("著　{}", book.creator.trim()))
            }
        } else {
            for p in &m.people {
                let role = match p.role.as_str() {
                    "aut" => "著",
                    "trl" => "訳",
                    "edt" => "編",
                    "ill" => "絵",
                    "pht" => "写真",
                    _ => "協力",
                };
                push(&mut lines, &format!("{role}　{}", p.name.trim()))
            }
        }
    }
    if f.date && !book.date.trim().is_empty() {
        push(&mut lines, &format!("{} 発行", book.date.trim()))
    }
    push(&mut lines, &c.edition);
    if f.publisher && !book.publisher.trim().is_empty() {
        push(&mut lines, &format!("出版者　{}", book.publisher.trim()))
    }
    if f.series && !m.series.trim().is_empty() {
        push(
            &mut lines,
            &format!(
                "シリーズ　{}{}",
                m.series.trim(),
                if m.series_position.is_empty() {
                    String::new()
                } else {
                    format!("　{}", m.series_position)
                }
            ),
        )
    }
    if f.rights {
        push(&mut lines, &m.rights)
    }
    if f.source && !m.source.trim().is_empty() {
        push(&mut lines, &format!("底本・出典　{}", m.source.trim()))
    }
    if f.relations {
        for v in &m.relations {
            push(&mut lines, v)
        }
    }
    if f.identifiers {
        push(&mut lines, &book.identifier);
        for v in &m.identifiers {
            push(&mut lines, v)
        }
    }
    push(&mut lines, &c.additional);
    lines
}
pub fn render(book: &Book) -> Result<String, RenderError> {
    let c = &book.metadata.colophon;
    c.validate()?;
    if !c.enabled {
        return Ok(String::new());
    }
    let direction = if c.direction == Direction::Horizontal {
        " colophon-horizontal"
    } else {
        ""
    };
    let mut html=format!("<section class=\"generated-colophon{direction}\" epub:type=\"colophon\" role=\"doc-colophon\"><h1 class=\"colophon-heading\">{}</h1>",escape_html(c.heading.trim()));
    for text in entries(book) {
        html.push_str(&format!(
            "<div class=\"colophon-entry\">{}</div>",
            escape_html(&text)
        ))
    }
    html.push_str("</section>");
    Ok(html)
}
pub fn document(book: &Book) -> Result<String, RenderError> {
    Ok(document_xhtml(
        &book.metadata.colophon.heading,
        &render(book)?,
        if book.metadata.colophon.direction == Direction::Horizontal {
            WritingMode::HorizontalTb
        } else {
            book.writing_mode
        },
        metadata::language(book),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn book() -> Book {
        let (mut b, d) = import_aozora_text(
            "海辺の手紙",
            "本文［＃注参照：n1］。\n［＃ここから文末注：n1］\n文末の注\n［＃ここで文末注終わり］",
        );
        assert!(d.is_empty());
        b.creator = "著者".into();
        b.publisher = "空色出版".into();
        b.identifier = "urn:test:private".into();
        b.metadata.rights = "入力した権利<&>".into();
        b.metadata.colophon.enabled = true;
        b
    }
    fn zip_text(zip: &mut zip::ZipArchive<std::io::Cursor<Vec<u8>>>, path: &str) -> String {
        let mut s = String::new();
        use std::io::Read;
        zip.by_name(path).unwrap().read_to_string(&mut s).unwrap();
        s
    }
    #[test]
    fn disabled_has_no_generated_content_or_extra_files() {
        let mut b = book();
        b.metadata.colophon = Settings::default();
        let h = render_book_xhtml(&b).unwrap();
        assert!(!h.contains("generated-colophon"));
        let z = zip::ZipArchive::new(std::io::Cursor::new(export_epub(&b).unwrap())).unwrap();
        assert!(!z.file_names().any(|n| n.ends_with("colophon.xhtml")));
        assert!(render(&b).unwrap().is_empty());
    }
    #[test]
    fn one_final_document_after_endnotes_with_same_escaped_content() {
        let b = book();
        let h = render_book_xhtml(&b).unwrap();
        assert!(h.find("文末の注").unwrap() < h.find("generated-colophon").unwrap());
        assert_eq!(h.matches("class=\"generated-colophon").count(), 1);
        assert!(!h.contains("urn:test:private"));
        assert!(h.contains("入力した権利&lt;&amp;&gt;"));
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(export_epub(&b).unwrap())).unwrap();
        let col = zip_text(&mut z, "OEBPS/text/colophon.xhtml");
        assert!(col.contains(&render(&b).unwrap()));
        let opf = zip_text(&mut z, "OEBPS/package.opf");
        assert!(
            opf.contains("<itemref idref=\"chapter1\"/><itemref idref=\"generated-colophon\"/>")
        );
        assert_eq!(opf.matches("<dc:creator").count(), 1);
        assert!(zip_text(&mut z, "OEBPS/nav.xhtml").contains("href=\"text/colophon.xhtml\">奥付"));
        assert!(col.contains("body class=\"horizontal-tb\""));
    }
    #[test]
    fn selected_fields_empty_values_and_multiple_roles() {
        let mut b = book();
        b.metadata.people = vec![
            metadata::Person {
                name: "A".into(),
                role: "aut".into(),
                reading: "a".into(),
                contributor: false,
            },
            metadata::Person {
                name: "B".into(),
                role: "trl".into(),
                reading: "b".into(),
                contributor: false,
            },
        ];
        b.metadata.colophon.fields.rights = false;
        b.metadata.colophon.fields.identifiers = true;
        b.metadata.colophon.additional = "追記\n<script>alert(1)</script>".into();
        b.metadata.colophon.edition = "初版".into();
        let lines = entries(&b);
        assert!(lines.contains(&"著　A".into()));
        assert!(lines.contains(&"訳　B".into()));
        assert!(!lines.iter().any(|s| s.contains("発行")));
        assert!(!lines.iter().any(|s| s.contains("権利")));
        assert!(lines.contains(&b.identifier));
        assert!(lines.contains(&"初版".into()));
        let h = render(&b).unwrap();
        assert!(!h.contains("<script>"));
        assert!(h.contains("&lt;script&gt;"));
    }
    #[test]
    fn toc_and_direction_are_independent_of_content() {
        let mut b = book();
        b.metadata.colophon.toc = false;
        b.metadata.colophon.direction = Direction::SameAsBody;
        assert!(document(&b).unwrap().contains("body class=\"vertical-rl\""));
        assert!(!navigation::for_book(&b)
            .iter()
            .any(|n| n.generated.is_some()));
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(export_epub(&b).unwrap())).unwrap();
        assert!(!zip_text(&mut z, "OEBPS/nav.xhtml").contains("colophon.xhtml"));
        assert!(z.by_name("OEBPS/text/colophon.xhtml").is_ok());
    }
    #[test]
    fn preview_preserves_source_maps_and_serialized_settings() {
        let source = "本文😀［＃中見出し］\n既存の奥付";
        let mut input:app::ManuscriptInput=serde_json::from_value(serde_json::json!({"title":"本","creator":"人","identifier":"id","source":source,"writing_mode":"vertical_rl"})).unwrap();
        let old = app::preview(&input).unwrap();
        input.metadata.colophon.enabled = true;
        input.metadata.colophon.additional = "自由な追記".into();
        let new = app::preview(&input).unwrap();
        assert_eq!(old.book.chapters, new.book.chapters);
        assert_eq!(old.source_map, new.source_map);
        assert_eq!(old.block_lines, new.block_lines);
        assert_eq!(input.source, source);
        let node = new.navigation.last().unwrap();
        assert_eq!(node.generated.as_deref(), Some("colophon"));
        let round: app::ManuscriptInput =
            serde_json::from_str(&serde_json::to_string(&input).unwrap()).unwrap();
        assert_eq!(round.metadata.colophon, input.metadata.colophon);
        assert!(app::colophon_preview(&input)
            .unwrap()
            .contains("自由な追記"));
    }
    #[test]
    fn invalid_settings_do_not_generate_broken_xml() {
        let mut b = book();
        b.metadata.colophon.heading = " ".into();
        assert!(export_epub(&b).is_err());
        b.metadata.colophon.heading = "奥付".into();
        b.metadata.colophon.additional = "不正\0文字".into();
        assert!(export_epub(&b).is_err());
    }
}
