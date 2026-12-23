use serde::{Deserialize, Serialize};
use soraepub_core::{app::ManuscriptInput, EpubAsset};
#[derive(Serialize)]
pub struct Project {
    pub format: String,
    pub version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_folder: Option<String>,
    #[serde(flatten)]
    pub input: ManuscriptInput,
}
// 明示フィールドで直接デシリアライズし、flattenが画像の各バイトを中間Valueへ展開するのを避ける。
impl<'de> Deserialize<'de> for Project {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Fields {
            #[serde(default)]
            metadata: soraepub_core::metadata::Metadata,
            #[serde(default)]
            image_folder: Option<String>,
            #[serde(default)]
            title_reading: String,
            #[serde(default)]
            creator_reading: String,
            format: String,
            version: u32,
            title: String,
            #[serde(default)]
            creator: String,
            identifier: String,
            source: String,
            writing_mode: soraepub_core::WritingMode,
            #[serde(default)]
            assets: Vec<EpubAsset>,
            #[serde(default)]
            publisher: String,
            #[serde(default)]
            date: String,
            #[serde(default)]
            description: String,
            #[serde(default)]
            cover_path: Option<String>,
        }
        let f = Fields::deserialize(deserializer)?;
        Ok(Self {
            // 古いWindows版の相対パスも他OSで読めるようにする。
            // ドライブ指定/UNCを含む絶対パスは移動可能な参照ではないため変換しない。
            image_folder: f.image_folder.map(|path| {
                if !path.starts_with(['/', '\\']) && !path.contains(':') {
                    path.replace('\\', "/")
                } else {
                    path
                }
            }),
            format: f.format,
            version: f.version,
            input: ManuscriptInput {
                metadata: f.metadata,
                title: f.title,
                title_reading: f.title_reading,
                creator_reading: f.creator_reading,
                creator: f.creator,
                identifier: f.identifier,
                source: f.source,
                writing_mode: f.writing_mode,
                assets: f.assets,
                publisher: f.publisher,
                date: f.date,
                description: f.description,
                cover_path: f.cover_path,
            },
        })
    }
}
impl Project {
    pub fn read(data: &[u8]) -> Result<Self, String> {
        let mut p: Self =
            serde_json::from_slice(data.strip_prefix(&[239, 187, 191]).unwrap_or(data))
                .map_err(|e| e.to_string())?;
        if p.format != "soraepub-project" || ![1, 2, 3, 4, 5, 6].contains(&p.version) {
            return Err("対応する本のファイルではありません".into());
        }
        p.input.metadata.validate().map_err(|e| e.to_string())?;
        if p.input.cover_path.is_none() {
            p.input.cover_path = p
                .input
                .assets
                .iter()
                .find(|a| a.cover)
                .map(|a| a.path.clone());
        }
        Ok(p)
    }
}
pub fn merge(input: &mut ManuscriptInput, stored: &[EpubAsset]) {
    for a in stored {
        if !input.assets.iter().any(|b| b.path == a.path) {
            input.assets.push(a.clone())
        }
    }
    if let Some(path) = &input.cover_path {
        for a in &mut input.assets {
            a.cover = &a.path == path;
        }
    }
}

pub fn referenced(input: &ManuscriptInput) -> Result<Vec<String>, String> {
    let output = soraepub_core::app::preview(input).map_err(|e| e.to_string())?;
    let mut paths = Vec::new();
    fn visit(blocks: &[soraepub_core::Block], paths: &mut Vec<String>) {
        for block in blocks {
            let value = serde_json::to_value(block).unwrap();
            collect(&value, paths)
        }
    }
    fn collect(value: &serde_json::Value, paths: &mut Vec<String>) {
        match value {
            serde_json::Value::Object(map) => {
                if let Some(path) = map.get("path").and_then(|p| p.as_str()) {
                    paths.push(path.into())
                }
                if let Some(path) = map.get("image").and_then(|p| p.as_str()) {
                    paths.push(path.into())
                }
                for v in map.values() {
                    collect(v, paths)
                }
            }
            serde_json::Value::Array(items) => {
                for v in items {
                    collect(v, paths)
                }
            }
            _ => {}
        }
    }
    for chapter in &output.book.chapters {
        visit(&chapter.blocks, &mut paths)
    }
    if let Some(cover) = &input.cover_path {
        if !cover.is_empty() {
            paths.push(cover.clone())
        }
    }
    paths.sort();
    paths.dedup();
    Ok(paths)
}
pub fn load_references(input: &mut ManuscriptInput, root: &std::path::Path) -> Result<(), String> {
    for path in referenced(input)? {
        let data = crate::files::load_external(root, &path)
            .map_err(|e| format!("画像を読めません：{path}（{e}）"))?;
        input.assets.retain(|a| a.path != path);
        input.assets.push(EpubAsset {
            media_type: if path.to_lowercase().ends_with(".png") {
                "image/png"
            } else if path.to_lowercase().ends_with(".gif") {
                "image/gif"
            } else {
                "image/jpeg"
            }
            .into(),
            path,
            data,
            cover: false,
        });
    }
    Ok(())
}
pub fn compact(
    p: &mut Project,
    destination: &std::path::Path,
    stored: &[EpubAsset],
    root: Option<&std::path::Path>,
) -> Result<Option<std::path::PathBuf>, String> {
    let mut all = p.input.assets.clone();
    for a in stored {
        if !all.iter().any(|b| b.path == a.path) {
            all.push(a.clone())
        }
    }
    let sidecar = if !all.is_empty() {
        let parent = destination.parent().ok_or("保存先なし")?;
        let stem = destination
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let mut index = 0;
        let folder = loop {
            let folder = parent.join(format!("{stem}.images{index}"));
            match std::fs::create_dir(&folder) {
                Ok(()) => break folder,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => index += 1,
                Err(e) => return Err(e.to_string()),
            }
        };
        for a in &all {
            if !a.path.split('/').all(|part| {
                !part.is_empty()
                    && part != ".."
                    && part != "."
                    && part
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
            }) {
                return Err(format!("安全に保存できない画像名：{}", a.path));
            }
            let path = folder.join(&a.path);
            std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
            crate::files::atomic_write(&path, &a.data).map_err(|e| e.to_string())?;
        }
        Some(folder)
    } else {
        None
    };
    let folder = root.map(std::path::Path::to_path_buf).or(sidecar);
    p.image_folder = folder
        .as_ref()
        .map(|f| match f.strip_prefix(destination.parent().unwrap()) {
            Ok(relative) => relative
                .components()
                .map(|part| part.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/"),
            Err(_) => f.to_string_lossy().into_owned(),
        });
    p.version = if !p.input.metadata.accessibility.is_empty() {
        6
    } else if p.input.metadata.split_at_large_headings {
        5
    } else {
        4
    };
    p.input.assets.clear();
    Ok(folder)
}

// Windowsでも使える保存名。書名そのものは変更しない。
pub fn suggested_name(title: &str, extension: &str) -> String {
    let clean: String = title
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(80)
        .collect();
    let clean = clean.trim().trim_end_matches('.');
    let stem = if clean.is_empty() { "SoraEPUB" } else { clean };
    let reserved = stem.split('.').next().unwrap_or("").to_ascii_uppercase();
    let prefix = if matches!(reserved.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (reserved.len() == 4
            && (reserved.starts_with("COM") || reserved.starts_with("LPT"))
            && matches!(reserved.as_bytes()[3], b'1'..=b'9'))
    {
        "_"
    } else {
        ""
    };
    format!("{prefix}{stem}.{extension}")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn image_folder_paths_are_portable_without_changing_absolute_paths() {
        let json = serde_json::json!({"format":"soraepub-project","version":4,"title":"本","identifier":"id","source":"本文","writing_mode":"vertical_rl"});
        for (path, expected) in [
            (r"book\images", "book/images"),
            (r"C:\book\images", r"C:\book\images"),
            (r"\\server\images", r"\\server\images"),
        ] {
            let mut value = json.clone();
            value["image_folder"] = path.into();
            assert_eq!(
                Project::read(&serde_json::to_vec(&value).unwrap())
                    .unwrap()
                    .image_folder
                    .as_deref(),
                Some(expected)
            );
        }
        let mut p = Project::read(&serde_json::to_vec(&json).unwrap()).unwrap();
        let base = std::env::temp_dir();
        compact(
            &mut p,
            &base.join("book.sora"),
            &[],
            Some(&base.join("book").join("images")),
        )
        .unwrap();
        assert_eq!(p.image_folder.as_deref(), Some("book/images"));
    }
    #[test]
    fn suggested_names_keep_titles_and_avoid_invalid_or_reserved_names() {
        for (title, expected) in [
            ("本の名前", "本の名前.sora"),
            ("", "SoraEPUB.sora"),
            ("../a:b?", ".._a_b_.sora"),
            ("CON", "_CON.sora"),
            ("NUL.txt", "_NUL.txt.sora"),
        ] {
            assert_eq!(suggested_name(title, "sora"), expected);
            assert_eq!(
                suggested_name(title, "txt"),
                expected.replace(".sora", ".txt")
            );
        }
    }
    #[test]
    fn accessibility_requires_generation_six_and_survives_reopen() {
        let json = serde_json::json!({"format":"soraepub-project","version":4,"title":"本","creator":"人","identifier":"id","source":"元の本文","writing_mode":"vertical_rl","metadata":{"rights":"元の権利","accessibility":{"access_modes":["textual"],"sufficient_modes":[["textual"]],"features":["tableOfContents"],"hazards":["unknown"],"summary":"未確認の事項"}}});
        let mut p = Project::read(&serde_json::to_vec(&json).unwrap()).unwrap();
        let original = p.input.clone();
        let destination = std::env::temp_dir().join("soraepub-accessibility-setting.sora");
        compact(&mut p, &destination, &[], None).unwrap();
        assert_eq!(p.version, 6);
        let round = Project::read(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(round.input.metadata, original.metadata);
        assert_eq!(round.input.source, original.source);
        p.input.metadata.accessibility = Default::default();
        compact(&mut p, &destination, &[], None).unwrap();
        assert_eq!(p.version, 4);
        assert!(!serde_json::to_string(&p).unwrap().contains("accessibility"));
        let mut invalid = json;
        invalid["metadata"]["accessibility"]["hazards"] =
            serde_json::json!(["sound", "noSoundHazard"]);
        assert!(Project::read(&serde_json::to_vec(&invalid).unwrap()).is_err());
    }
    #[test]
    fn heading_split_requires_generation_five_only_when_enabled() {
        let json = serde_json::json!({"format":"soraepub-project","version":4,"title":"本","creator":"人","identifier":"id","source":"元の本文","writing_mode":"vertical_rl"});
        let mut p = Project::read(&serde_json::to_vec(&json).unwrap()).unwrap();
        let destination = std::env::temp_dir().join("soraepub-heading-setting.sora");
        for enabled in [true, false] {
            p.input.metadata.split_at_large_headings = enabled;
            compact(&mut p, &destination, &[], None).unwrap();
            assert_eq!(p.version, if enabled { 5 } else { 4 });
            let bytes = serde_json::to_vec(&p).unwrap();
            assert_eq!(
                Project::read(&bytes)
                    .unwrap()
                    .input
                    .metadata
                    .split_at_large_headings,
                enabled
            );
            assert_eq!(p.input.source, "元の本文");
        }
    }
    #[test]
    fn reads_all_supported_generations_and_keeps_colophon_settings() {
        for version in 1..=6 {
            let json = serde_json::json!({"format":"soraepub-project","version":version,"title":"本","creator":"人","identifier":"id","source":"元の本文","writing_mode":"vertical_rl","assets":[]});
            let mut p = Project::read(&serde_json::to_vec(&json).unwrap()).unwrap();
            assert!(!p.input.metadata.colophon.enabled);
            p.version = 4;
            p.input.metadata.colophon.enabled = true;
            p.input.metadata.colophon.additional = "追記".into();
            let round = Project::read(&serde_json::to_vec(&p).unwrap()).unwrap();
            assert!(round.input.metadata.colophon.enabled);
            assert_eq!(round.input.metadata.colophon.additional, "追記");
            assert_eq!(round.input.source, "元の本文");
        }
        let json = serde_json::json!({"format":"soraepub-project","version":7,"title":"本","identifier":"id","source":"本文","writing_mode":"vertical_rl"});
        assert!(Project::read(&serde_json::to_vec(&json).unwrap()).is_err());
    }
    #[test]
    fn old_project_roundtrip_keeps_unreferenced_image() {
        let data=br#"{"format":"soraepub-project","version":1,"title":"","creator":"","identifier":"id","writing_mode":"vertical_rl","source":"text","assets":[{"path":"a.gif","media_type":"image/gif","data":[1,2,3],"cover":true}]}"#;
        let mut p = Project::read(data).unwrap();
        let assets = std::mem::take(&mut p.input.assets);
        merge(&mut p.input, &assets);
        assert_eq!(
            Project::read(&serde_json::to_vec(&p).unwrap())
                .unwrap()
                .input
                .assets,
            assets
        );
    }
    #[test]
    fn compact_project_preserves_images_and_loads_only_references() {
        let root = std::env::temp_dir().join(format!("soraepub-project-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let original=br#"{"format":"soraepub-project","version":1,"title":"book","creator":"author","identifier":"id","writing_mode":"vertical_rl","source":"text","assets":[{"path":"a.gif","media_type":"image/gif","data":[1,2,3],"cover":true},{"path":"unused.png","media_type":"image/png","data":[4,5]}]}"#;
        let mut p = Project::read(original).unwrap();
        let stored = std::mem::take(&mut p.input.assets);
        let folder = compact(&mut p, &root.join("book.sora"), &stored, None)
            .unwrap()
            .unwrap();
        assert_eq!(p.version, 4);
        assert!(p.input.assets.is_empty());
        assert_eq!(std::fs::read(folder.join("unused.png")).unwrap(), [4, 5]);
        let reloaded = Project::read(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(root.join(reloaded.image_folder.unwrap()), folder);
        load_references(&mut p.input, &folder).unwrap();
        assert_eq!(p.input.assets.len(), 1);
        assert_eq!(p.input.assets[0].path, "a.gif");
        assert_eq!(p.input.assets[0].data, [1, 2, 3]);
        std::fs::remove_file(folder.join("a.gif")).unwrap();
        assert!(load_references(&mut p.input, &folder)
            .unwrap_err()
            .contains("a.gif"));
        std::fs::remove_dir_all(root).unwrap();
    }
}
