//! 制作者が確認したアクセシビリティ書誌。本文から推測した値は追加しない。
use crate::{render::escape_html, RenderError};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Accessibility {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub access_modes: Vec<String>,
    /// 内側は同時に必要な感覚、外側は代替可能な利用方法。
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sufficient_modes: Vec<Vec<String>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hazards: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub summary: String,
}

pub const MODES: &[&str] = &[
    "auditory",
    "tactile",
    "textual",
    "visual",
    "chartOnVisual",
    "chemOnVisual",
    "diagramOnVisual",
    "mathOnVisual",
    "musicOnVisual",
    "textOnVisual",
    "colorDependent",
];
pub const FEATURES: &[&str] = &[
    "alternativeText",
    "ARIA",
    "audioDescription",
    "braille",
    "ChemML",
    "closedCaptions",
    "describedMath",
    "displayTransformability",
    "fullRubyAnnotations",
    "highContrastAudio",
    "highContrastDisplay",
    "horizontalWriting",
    "index",
    "largePrint",
    "latex",
    "latex-chemistry",
    "longDescription",
    "MathML",
    "MathML-chemistry",
    "none",
    "openCaptions",
    "pageBreakMarkers",
    "pageNavigation",
    "readingOrder",
    "rubyAnnotations",
    "signLanguage",
    "structuralNavigation",
    "synchronizedAudioText",
    "tableOfContents",
    "tactileGraphic",
    "tactileObject",
    "taggedPDF",
    "timingControl",
    "transcript",
    "ttsMarkup",
    "unknown",
    "unlocked",
    "verticalWriting",
    "withAdditionalWordSegmentation",
    "withoutAdditionalWordSegmentation",
];
pub const HAZARDS: &[&str] = &[
    "flashing",
    "motionSimulation",
    "sound",
    "none",
    "noFlashingHazard",
    "noMotionSimulationHazard",
    "noSoundHazard",
    "unknown",
    "unknownFlashingHazard",
    "unknownMotionSimulationHazard",
    "unknownSoundHazard",
];

fn invalid(message: &str) -> RenderError {
    RenderError::InvalidMetadata(format!("アクセシビリティ：{message}"))
}
fn terms(values: &[String], allowed: &[&str]) -> Result<(), RenderError> {
    let mut seen = std::collections::HashSet::new();
    for value in values {
        if !allowed.contains(&value.as_str()) || !seen.insert(value) {
            return Err(invalid("値が未対応、空、または重複しています"));
        }
    }
    Ok(())
}
fn exclusive(values: &[String]) -> Result<(), RenderError> {
    if values.len() > 1 && values.iter().any(|v| v == "none" || v == "unknown") {
        return Err(invalid("none・unknownは他の値と併記できません"));
    }
    Ok(())
}
impl Accessibility {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<(), RenderError> {
        terms(&self.access_modes, MODES)?;
        terms(&self.features, FEATURES)?;
        terms(&self.hazards, HAZARDS)?;
        exclusive(&self.features)?;
        exclusive(&self.hazards)?;
        for group in [
            ["flashing", "noFlashingHazard", "unknownFlashingHazard"],
            [
                "motionSimulation",
                "noMotionSimulationHazard",
                "unknownMotionSimulationHazard",
            ],
            ["sound", "noSoundHazard", "unknownSoundHazard"],
        ] {
            if self
                .hazards
                .iter()
                .filter(|v| group.contains(&v.as_str()))
                .count()
                > 1
            {
                return Err(invalid("同じ危険要因について有無・未確認を併記できません"));
            }
        }
        let mut combinations = std::collections::HashSet::new();
        for combination in &self.sufficient_modes {
            if combination.is_empty() {
                return Err(invalid("利用方法の組合せが空です"));
            }
            terms(combination, &["auditory", "tactile", "textual", "visual"])?;
            let mut key = combination.clone();
            key.sort();
            if !combinations.insert(key) {
                return Err(invalid("利用方法の組合せが重複しています"));
            }
        }
        if !self.summary.chars().all(crate::render::xml_char)
            || (!self.summary.is_empty() && self.summary.trim().is_empty())
        {
            return Err(invalid(
                "説明文に空白だけ、または使用できない制御文字があります",
            ));
        }
        Ok(())
    }
    pub(crate) fn opf(&self) -> String {
        let mut out = String::new();
        let mut add = |key: &str, value: &str| {
            out.push_str(&format!(
                "<meta property=\"schema:{key}\">{}</meta>",
                escape_html(value)
            ))
        };
        for value in &self.access_modes {
            add("accessMode", value);
        }
        for values in &self.sufficient_modes {
            add("accessModeSufficient", &values.join(","));
        }
        for value in &self.features {
            add("accessibilityFeature", value);
        }
        for value in &self.hazards {
            add("accessibilityHazard", value);
        }
        if !self.summary.is_empty() {
            add("accessibilitySummary", &self.summary);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_metadata_does_not_fill_other_properties() {
        for (json, property) in [
            (r#"{"access_modes":["textual"]}"#, "accessMode"),
            (
                r#"{"sufficient_modes":[["textual"]]}"#,
                "accessModeSufficient",
            ),
            (
                r#"{"features":["tableOfContents"]}"#,
                "accessibilityFeature",
            ),
            (r#"{"hazards":["unknown"]}"#, "accessibilityHazard"),
            (r#"{"summary":"未確認の事項"}"#, "accessibilitySummary"),
        ] {
            let value: Accessibility = serde_json::from_str(json).unwrap();
            value.validate().unwrap();
            let opf = value.opf();
            assert_eq!(opf.matches("<meta ").count(), 1);
            assert!(opf.contains(&format!("schema:{property}\"")));
            assert_eq!(
                serde_json::to_value(&value).unwrap(),
                serde_json::from_str::<serde_json::Value>(json).unwrap()
            );
        }
    }
    #[test]
    fn explicit_values_roundtrip_and_escape_without_claims() {
        let value: Accessibility = serde_json::from_value(serde_json::json!({
            "access_modes":["textual", "visual"],
            "sufficient_modes":[["textual"],["auditory","visual"]],
            "features":["tableOfContents"], "hazards":["unknown"],
            "summary":"説明<&\n未確認の事項"
        }))
        .unwrap();
        value.validate().unwrap();
        let text = value.opf();
        assert!(text.contains("schema:accessModeSufficient\">auditory,visual</meta>"));
        assert_eq!(text.matches("schema:accessModeSufficient").count(), 2);
        assert!(text.contains("説明&lt;&amp;\n未確認の事項"));
        assert!(!text.contains("conformsTo"));
        assert!(!text.contains("certifiedBy"));
        assert!(!text.contains(">none<"));
        let round: Accessibility =
            serde_json::from_str(&serde_json::to_string(&value).unwrap()).unwrap();
        assert_eq!(value, round);
    }
    #[test]
    fn unset_is_not_unknown_or_none_and_bad_combinations_fail() {
        assert!(Accessibility::default().opf().is_empty());
        let metadata: crate::metadata::Metadata = serde_json::from_str("{}").unwrap();
        assert!(!serde_json::to_string(&metadata)
            .unwrap()
            .contains("accessibility"));
        for json in [
            r#"{"features":["none","ARIA"]}"#,
            r#"{"hazards":["unknown","sound"]}"#,
            r#"{"hazards":["sound","noSoundHazard"]}"#,
            r#"{"access_modes":["textual","textual"]}"#,
            r#"{"features":["madeUp"]}"#,
            r#"{"sufficient_modes":[[]]}"#,
            r#"{"sufficient_modes":[["textual","visual"],["visual","textual"]]}"#,
            r#"{"summary":"  "}"#,
            r#"{"summary":"\u0000"}"#,
        ] {
            let value: Accessibility = serde_json::from_str(json).unwrap();
            assert!(value.validate().is_err(), "{json}");
        }
        assert!(serde_json::from_str::<Accessibility>(r#"{"conformsTo":"WCAG"}"#).is_err());
        for hazard in ["none", "unknown"] {
            let mut value = Accessibility::default();
            value.hazards.push(hazard.into());
            value.validate().unwrap();
            assert!(!value.is_empty());
            assert!(value.opf().contains(&format!(">{hazard}</meta>")));
        }
    }
}
