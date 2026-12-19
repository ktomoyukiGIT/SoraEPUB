pub use crate::metadata_accessibility::Accessibility;
use crate::render::escape_html;
use crate::*;
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    #[serde(default = "author_role")]
    pub role: String,
    #[serde(default)]
    pub reading: String,
    #[serde(default)]
    pub contributor: bool,
}
fn author_role() -> String {
    "aut".into()
}
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Metadata {
    #[serde(skip_serializing_if = "Accessibility::is_empty")]
    pub accessibility: Accessibility,
    #[serde(skip_serializing_if = "is_false")]
    pub split_at_large_headings: bool,
    #[serde(skip_serializing_if = "colophon::Settings::is_default")]
    pub colophon: colophon::Settings,
    pub people: Vec<Person>,
    pub languages: Vec<String>,
    pub subjects: Vec<String>,
    pub rights: String,
    pub source: String,
    pub relations: Vec<String>,
    pub coverage: String,
    pub work_type: String,
    pub identifiers: Vec<String>,
    pub subtitle: String,
    pub alternate_titles: Vec<String>,
    pub series: String,
    pub series_position: String,
}
impl Metadata {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<(), RenderError> {
        self.colophon.validate()?;
        self.accessibility.validate()?;
        for p in &self.people {
            if p.name.trim().is_empty()
                || !matches!(
                    p.role.as_str(),
                    "aut" | "trl" | "edt" | "ill" | "pht" | "ctb"
                )
            {
                return Err(RenderError::InvalidMetadata(
                    "作者の名前・役割を確認してください".into(),
                ));
            }
        }
        for language in &self.languages {
            if language.len() > 63
                || language.split('-').any(|p| {
                    p.is_empty() || p.len() > 8 || !p.bytes().all(|b| b.is_ascii_alphanumeric())
                })
                || !language
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_alphabetic)
            {
                return Err(RenderError::InvalidMetadata(
                    "言語はja、en、zh-Hantなどの形式で指定してください".into(),
                ));
            }
        }
        if !self.series_position.is_empty()
            && (self.series.trim().is_empty()
                || self
                    .series_position
                    .split('.')
                    .any(|p| p.is_empty() || p.parse::<u32>().is_err()))
        {
            return Err(RenderError::InvalidMetadata(
                "巻順はシリーズ名と、1や2.1などの数字で指定してください".into(),
            ));
        }
        Ok(())
    }
}
pub(crate) fn language(book: &Book) -> &str {
    book.metadata
        .languages
        .first()
        .map(String::as_str)
        .unwrap_or(&book.language)
}
pub(crate) fn opf(book: &Book) -> String {
    let m = &book.metadata;
    let mut out = String::from("<dc:format>application/epub+zip</dc:format>");
    if !m.people.is_empty() {
        for (i, p) in m.people.iter().enumerate() {
            let tag = if p.contributor {
                "contributor"
            } else {
                "creator"
            };
            let id = format!("person{}", i + 1);
            out.push_str(&format!("<dc:{tag} id=\"{id}\">{}</dc:{tag}><meta refines=\"#{id}\" property=\"role\" scheme=\"marc:relators\">{}</meta>",escape_html(&p.name),escape_html(&p.role)));
            if !p.reading.is_empty() {
                out.push_str(&format!(
                    "<meta refines=\"#{id}\" property=\"file-as\">{}</meta>",
                    escape_html(&p.reading)
                ));
            }
        }
    } else if !book.creator.trim().is_empty() {
        out.push_str(&format!(
            "<dc:creator id=\"creator\">{}</dc:creator>",
            escape_html(&book.creator)
        ));
        if !book.creator_reading.trim().is_empty() {
            out.push_str(&format!(
                "<meta refines=\"#creator\" property=\"file-as\">{}</meta>",
                escape_html(&book.creator_reading)
            ));
        }
    }
    if !book.title_reading.trim().is_empty() {
        out.push_str(&format!(
            "<meta refines=\"#title\" property=\"file-as\">{}</meta>",
            escape_html(&book.title_reading)
        ));
    }
    for (tag, value) in [
        ("publisher", &book.publisher),
        ("date", &book.date),
        ("description", &book.description),
        ("rights", &m.rights),
        ("source", &m.source),
        ("coverage", &m.coverage),
        ("type", &m.work_type),
    ] {
        if !value.trim().is_empty() {
            out.push_str(&format!("<dc:{tag}>{}</dc:{tag}>", escape_html(value)));
        }
    }
    for (tag, values) in [
        ("subject", &m.subjects),
        ("relation", &m.relations),
        ("identifier", &m.identifiers),
    ] {
        for value in values {
            if !value.trim().is_empty() {
                out.push_str(&format!("<dc:{tag}>{}</dc:{tag}>", escape_html(value)));
            }
        }
    }
    let mut extra_titles = m.alternate_titles.clone();
    if !m.subtitle.is_empty() {
        extra_titles.insert(0, m.subtitle.clone());
    }
    for (i, title) in extra_titles.iter().enumerate() {
        if !title.trim().is_empty() {
            out.push_str(&format!("<dc:title id=\"extra-title{i}\">{}</dc:title><meta refines=\"#extra-title{i}\" property=\"title-type\">{}</meta>",escape_html(title),if i==0&&!m.subtitle.is_empty(){"subtitle"}else{"alternative"}));
        }
    }
    if !extra_titles.is_empty() {
        out.push_str("<meta refines=\"#title\" property=\"title-type\">main</meta>");
    }
    if !m.series.trim().is_empty() {
        out.push_str(&format!("<meta property=\"belongs-to-collection\" id=\"series\">{}</meta><meta refines=\"#series\" property=\"collection-type\">series</meta>",escape_html(&m.series)));
        if !m.series_position.is_empty() {
            out.push_str(&format!(
                "<meta refines=\"#series\" property=\"group-position\">{}</meta>",
                escape_html(&m.series_position)
            ));
        }
    }
    let languages = if m.languages.is_empty() {
        vec![language(book).to_string()]
    } else {
        m.languages.clone()
    };
    for value in languages {
        out.push_str(&format!(
            "<dc:language>{}</dc:language>",
            escape_html(&value)
        ));
    }
    out.push_str(&m.accessibility.opf());
    out
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expanded_metadata_survives_roundtrip_and_is_escaped_in_opf() {
        let b = Book {
            title: "本".into(),
            metadata: Metadata {
                split_at_large_headings: false,
                people: vec![
                    Person {
                        name: "著者<&".into(),
                        role: "aut".into(),
                        reading: "ちょしゃ".into(),
                        contributor: false,
                    },
                    Person {
                        name: "訳者".into(),
                        role: "trl".into(),
                        reading: "やくしゃ".into(),
                        contributor: true,
                    },
                ],
                languages: vec!["ja".into(), "en".into()],
                subjects: vec!["小説".into()],
                rights: "権利".into(),
                source: "底本".into(),
                relations: vec!["https://example.org/?a=1&b=2".into()],
                coverage: "日本".into(),
                work_type: "Text".into(),
                identifiers: vec!["urn:isbn:9780000000000".into()],
                subtitle: "副題".into(),
                alternate_titles: vec!["別題".into()],
                series: "シリーズ".into(),
                series_position: "2.1".into(),
                colophon: Default::default(),
                accessibility: Default::default(),
            },
            ..Default::default()
        };
        b.metadata.validate().unwrap();
        let o = opf(&b);
        assert!(o.contains("著者&lt;&amp;"));
        assert!(o.contains("dc:contributor"));
        assert!(o.contains("scheme=\"marc:relators\">trl"));
        assert!(o.contains("group-position\">2.1"));
        assert_eq!(o.matches("<dc:language>").count(), 2);
        assert!(o.contains("a=1&amp;b=2"));
        let round: Book = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        assert_eq!(round.metadata, b.metadata);
    }
    #[test]
    fn old_book_defaults_and_invalid_metadata() {
        let b:Book=serde_json::from_value(serde_json::json!({"title":"旧","creator":"著者","identifier":"id","language":"ja","writing_mode":"vertical_rl","chapters":[]})).unwrap();
        assert!(b.metadata.is_empty());
        assert!(b.notes.is_empty());
        assert!(opf(&b).contains("著者"));
        for value in ["", "ja<script>", "ja_XX", "ja-abcdefghi"] {
            let m = Metadata {
                languages: vec![value.into()],
                ..Default::default()
            };
            assert!(m.validate().is_err());
        }
        let m = Metadata {
            series_position: "1".into(),
            ..Default::default()
        };
        assert!(m.validate().is_err());
    }
}
