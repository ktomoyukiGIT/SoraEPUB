//! 作業コピー専用の保存域。制作ファイルや外部の画像フォルダへ書き込まない。
use serde::{Deserialize, Serialize};
use soraepub_core::{app::ManuscriptInput, EpubAsset};
use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn private_dir(path: &Path) -> Result<(), String> {
    fs::create_dir_all(path).map_err(error)?;
    if fs::symlink_metadata(path)
        .map_err(error)?
        .file_type()
        .is_symlink()
    {
        return Err("作業コピーの保存先がリンクになっています".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).map_err(error)?;
    }
    Ok(())
}
fn atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    crate::files::atomic_write(path, data).map_err(error)?;
    // Windowsでは通常のFile::openでディレクトリを開けない。
    // 本体の同期はatomic_writeで全OS実施し、Unixでは親ディレクトリも同期する。
    #[cfg(unix)]
    File::open(path.parent().ok_or("保存先なし")?)
        .and_then(|f| f.sync_all())
        .map_err(error)?;
    Ok(())
}
fn piece(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}
fn plain_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && !m.file_type().is_symlink())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct StoredAsset {
    path: String,
    media_type: String,
    cover: bool,
    file: String,
}
#[derive(Clone, Serialize, Deserialize)]
struct Snapshot {
    format: String,
    version: u32,
    revision: u64,
    updated_at: u64,
    name: String,
    original_project: Option<PathBuf>,
    image_folder: Option<PathBuf>,
    input: ManuscriptInput,
    cursor: usize,
    assets: Vec<StoredAsset>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Candidate {
    pub id: String,
    pub name: String,
    pub updated_at: u64,
    pub original_project: Option<PathBuf>,
    pub previous_generation: bool,
}
#[derive(Default, Serialize)]
pub struct Scan {
    pub candidates: Vec<Candidate>,
    pub warnings: Vec<String>,
}
pub struct Loaded {
    pub input: ManuscriptInput,
    pub name: String,
    pub cursor: usize,
    pub image_folder: Option<PathBuf>,
    claim: Claim,
}
struct Claim {
    id: String,
    _lock: Option<File>,
}
struct Live {
    token: String,
    revision: u64,
    saved: u64,
    next_asset: u64,
    asset_cache: HashMap<u64, Vec<StoredAsset>>,
    cached_epoch: Option<u64>,
    cached_assets: Vec<StoredAsset>,
    source: Option<Claim>,
}
pub struct Store {
    root: PathBuf,
    session: String,
    _lock: File,
    next_book: u64,
    live: HashMap<String, Live>,
}
impl Store {
    pub fn new(root: PathBuf) -> Result<Self, String> {
        private_dir(&root)?;
        let session = format!(
            "{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(error)?
                .as_nanos()
        );
        let directory = root.join(&session);
        private_dir(&directory)?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(directory.join("session.lock"))
            .map_err(error)?;
        lock.try_lock().map_err(error)?;
        Ok(Self {
            root,
            session,
            _lock: lock,
            next_book: 0,
            live: HashMap::new(),
        })
    }
    fn directory(&self, id: &str) -> Result<PathBuf, String> {
        let parts: Vec<_> = id.split('/').collect();
        if parts.len() != 2 || !parts.iter().all(|s| piece(s)) {
            return Err("復旧用コピーの指定が不正です".into());
        }
        let session = self.root.join(parts[0]);
        let book = session.join(parts[1]);
        if fs::symlink_metadata(&session)
            .map_err(error)?
            .file_type()
            .is_symlink()
            || fs::symlink_metadata(&book)
                .map_err(error)?
                .file_type()
                .is_symlink()
        {
            return Err("復旧用コピーの場所が不正です".into());
        }
        Ok(book)
    }
    fn claim(&self, id: &str) -> Result<Option<Claim>, String> {
        self.directory(id)?;
        if self
            .live
            .values()
            .any(|e| e.token == id || e.source.as_ref().is_some_and(|c| c.id == id))
        {
            return Ok(None);
        }
        let session = id.split('/').next().unwrap();
        if session == self.session {
            return Ok(Some(Claim {
                id: id.into(),
                _lock: None,
            }));
        }
        let lock_path = self.root.join(session).join("session.lock");
        if !plain_file(&lock_path) {
            return Err("復旧用コピーのロックを確認できません".into());
        }
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .open(lock_path)
            .map_err(error)?;
        match lock.try_lock() {
            Ok(()) => Ok(Some(Claim {
                id: id.into(),
                _lock: Some(lock),
            })),
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(e) => Err(error(e)),
        }
    }
    pub fn begin(&mut self, label: &str, discard: bool) -> Result<String, String> {
        if discard {
            if let Some(token) = self.live.get(label).map(|e| e.token.clone()) {
                self.finish(label, &token)?;
            }
        }
        self.next_book += 1;
        let token = format!("{}/book-{}", self.session, self.next_book);
        let dir = self.root.join(&token);
        private_dir(&dir)?;
        private_dir(&dir.join("assets"))?;
        self.live.insert(
            label.into(),
            Live {
                token: token.clone(),
                revision: 0,
                saved: 0,
                next_asset: 0,
                asset_cache: HashMap::new(),
                cached_epoch: None,
                cached_assets: vec![],
                source: None,
            },
        );
        Ok(token)
    }
    fn best(&self, id: &str) -> Result<Option<(Snapshot, bool)>, String> {
        let dir = self.directory(id)?;
        let saved_path = dir.join("saved.json");
        let saved = if saved_path.exists() {
            if !plain_file(&saved_path) {
                return Err("保存済み位置が不正です".into());
            }
            serde_json::from_slice::<u64>(&fs::read(saved_path).map_err(error)?).map_err(error)?
        } else {
            0
        };
        let mut generations = Vec::new();
        for entry in fs::read_dir(&dir).map_err(error)? {
            let entry = entry.map_err(error)?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(revision) = name
                .strip_prefix("g-")
                .and_then(|s| s.strip_suffix(".json"))
                .and_then(|s| s.parse::<u64>().ok())
                .filter(|r| *r > saved)
            {
                generations.push((revision, entry.path()));
            }
        }
        generations.sort_by_key(|(r, _)| std::cmp::Reverse(*r));
        let mut broken = false;
        for (revision, path) in generations {
            let snapshot = if plain_file(&path) {
                fs::read(path)
                    .ok()
                    .and_then(|b| serde_json::from_slice::<Snapshot>(&b).ok())
            } else {
                None
            };
            if let Some(s) = snapshot.filter(|s| {
                s.format == "soraepub-recovery"
                    && [1, 2].contains(&s.version)
                    && s.revision == revision
                    && s.input.assets.is_empty()
            }) {
                if s.assets.iter().all(|a| {
                    a.file
                        .strip_prefix("assets/asset-")
                        .and_then(|v| v.strip_suffix(".bin"))
                        .is_some_and(|v| v.parse::<u64>().is_ok())
                        && plain_file(&dir.join(&a.file))
                }) {
                    return Ok(Some((s, broken)));
                }
            }
            broken = true;
        }
        if broken {
            Err("読める復旧用コピーがありません。保存領域は残しています".into())
        } else {
            Ok(None)
        }
    }
    pub fn scan(&self) -> Scan {
        let mut scan = Scan::default();
        let Ok(sessions) = fs::read_dir(&self.root) else {
            return scan;
        };
        for session in sessions.flatten() {
            if !session
                .file_type()
                .is_ok_and(|t| t.is_dir() && !t.is_symlink())
            {
                continue;
            }
            let name = session.file_name().to_string_lossy().into_owned();
            if !piece(&name) {
                continue;
            }
            let Ok(books) = fs::read_dir(session.path()) else {
                continue;
            };
            for book in books.flatten() {
                let book_name = book.file_name().to_string_lossy().into_owned();
                if !book
                    .file_type()
                    .is_ok_and(|t| t.is_dir() && !t.is_symlink())
                    || !piece(&book_name)
                {
                    continue;
                }
                let id = format!("{name}/{book_name}");
                match self.claim(&id) {
                    Ok(Some(_guard)) => match self.best(&id) {
                        Ok(Some((s, previous_generation))) => scan.candidates.push(Candidate {
                            id,
                            name: s.name,
                            updated_at: s.updated_at,
                            original_project: s.original_project,
                            previous_generation,
                        }),
                        Err(e) => scan.warnings.push(format!("{id}: {e}")),
                        _ => {}
                    },
                    Err(e) => scan.warnings.push(format!("{id}: {e}")),
                    _ => {}
                }
            }
        }
        scan.candidates
            .sort_by_key(|c| std::cmp::Reverse(c.updated_at));
        scan
    }
    pub fn load(&self, id: &str) -> Result<Loaded, String> {
        let claim = self
            .claim(id)?
            .ok_or("この復旧用コピーは別の画面で使用中です")?;
        let (mut s, _) = self.best(id)?.ok_or("復旧用コピーが見つかりません")?;
        let dir = self.directory(id)?;
        for a in &s.assets {
            s.input.assets.push(EpubAsset {
                path: a.path.clone(),
                media_type: a.media_type.clone(),
                cover: a.cover,
                data: fs::read(dir.join(&a.file)).map_err(error)?,
            });
        }
        Ok(Loaded {
            input: s.input,
            name: s.name,
            cursor: s.cursor,
            image_folder: s.image_folder,
            claim,
        })
    }
    pub fn adopt(&mut self, label: &str, loaded: &mut Loaded) -> Result<String, String> {
        let token = self.begin(label, true)?;
        let claim = std::mem::replace(
            &mut loaded.claim,
            Claim {
                id: String::new(),
                _lock: None,
            },
        );
        self.live.get_mut(label).unwrap().source = Some(claim);
        Ok(token)
    }
    fn delete_owned(&self, id: &str) -> Result<(), String> {
        let dir = self.directory(id)?;
        atomic(
            &dir.join("saved.json"),
            &serde_json::to_vec(&u64::MAX).map_err(error)?,
        )?;
        fs::remove_dir_all(dir).map_err(error)
    }
    pub fn discard_candidate(&self, id: &str) -> Result<(), String> {
        let _guard = self
            .claim(id)?
            .ok_or("使用中の作業コピーは削除できません")?;
        self.delete_owned(id)
    }
    pub fn finish(&mut self, label: &str, token: &str) -> Result<(), String> {
        if !self.live.get(label).is_some_and(|e| e.token == token) {
            return Ok(());
        }
        self.delete_owned(token)?;
        let entry = self.live.remove(label).unwrap();
        if let Some(source) = entry.source {
            self.delete_owned(&source.id)?;
        }
        Ok(())
    }
    pub fn saved(&mut self, label: &str, token: &str, revision: u64) -> Result<(), String> {
        let Some(entry) = self.live.get_mut(label).filter(|e| e.token == token) else {
            return Ok(());
        };
        let saved = entry.saved.max(revision);
        let dir = self.root.join(token);
        atomic(
            &dir.join("saved.json"),
            &serde_json::to_vec(&saved).map_err(error)?,
        )?;
        entry.saved = saved;
        for item in fs::read_dir(&dir).map_err(error)?.flatten() {
            let name = item.file_name().to_string_lossy().into_owned();
            if name
                .strip_prefix("g-")
                .and_then(|s| s.strip_suffix(".json"))
                .and_then(|s| s.parse::<u64>().ok())
                .is_some_and(|r| r <= saved)
            {
                fs::remove_file(item.path()).map_err(error)?;
            }
        }
        if let Some(source) = self.live.get_mut(label).unwrap().source.take() {
            self.delete_owned(&source.id)?;
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn write(
        &mut self,
        label: &str,
        token: &str,
        revision: u64,
        mut input: ManuscriptInput,
        name: String,
        cursor: usize,
        original_project: Option<PathBuf>,
        image_folder: Option<PathBuf>,
        assets: &[EpubAsset],
        asset_epoch: u64,
    ) -> Result<u64, String> {
        let entry = self
            .live
            .get_mut(label)
            .filter(|e| e.token == token)
            .ok_or("原稿が切り替わっています")?;
        if revision <= entry.saved || revision <= entry.revision {
            return Ok(0);
        }
        let dir = self.root.join(token);
        fn store_asset(entry: &mut Live, dir: &Path, a: &EpubAsset) -> Result<StoredAsset, String> {
            let mut hash = std::hash::DefaultHasher::new();
            a.path.hash(&mut hash);
            a.media_type.hash(&mut hash);
            a.cover.hash(&mut hash);
            a.data.hash(&mut hash);
            let key = hash.finish();
            if let Some(found) = entry.asset_cache.get(&key).and_then(|v| {
                v.iter().find(|f| {
                    f.path == a.path
                        && f.media_type == a.media_type
                        && f.cover == a.cover
                        && fs::read(dir.join(&f.file)).is_ok_and(|bytes| bytes == a.data)
                })
            }) {
                return Ok(found.clone());
            }
            entry.next_asset += 1;
            let file = format!("assets/asset-{}.bin", entry.next_asset);
            atomic(&dir.join(&file), &a.data)?;
            let stored = StoredAsset {
                path: a.path.clone(),
                media_type: a.media_type.clone(),
                cover: a.cover,
                file,
            };
            entry
                .asset_cache
                .entry(key)
                .or_default()
                .push(stored.clone());
            Ok(stored)
        }
        if entry.cached_epoch != Some(asset_epoch) {
            let mut stored = Vec::new();
            for a in assets {
                stored.push(store_asset(entry, &dir, a)?);
            }
            entry.cached_assets = stored;
            entry.cached_epoch = Some(asset_epoch);
        }
        let mut stored = entry.cached_assets.clone();
        for a in &input.assets {
            let image = store_asset(entry, &dir, a)?;
            stored.retain(|s| s.path != image.path);
            stored.push(image);
        }
        input.assets.clear();
        let updated_at = now();
        let snapshot = Snapshot {
            format: "soraepub-recovery".into(),
            // 旧版の復旧処理が新しい書誌を無視して再保存しないようにする。
            version: if input.metadata.accessibility.is_empty() {
                1
            } else {
                2
            },
            revision,
            updated_at,
            name,
            original_project,
            image_folder,
            input,
            cursor,
            assets: stored,
        };
        atomic(
            &dir.join(format!("g-{revision}.json")),
            &serde_json::to_vec(&snapshot).map_err(error)?,
        )?;
        entry.revision = revision;
        let source = entry.source.take();
        let mut generations: Vec<_> = fs::read_dir(&dir)
            .map_err(error)?
            .flatten()
            .filter_map(|e| {
                e.file_name()
                    .to_str()?
                    .strip_prefix("g-")?
                    .strip_suffix(".json")?
                    .parse::<u64>()
                    .ok()
                    .map(|r| (r, e.path()))
            })
            .collect();
        generations.sort_by_key(|(r, _)| std::cmp::Reverse(*r));
        for (_, path) in generations.into_iter().skip(2) {
            fs::remove_file(path).map_err(error)?;
        }
        if let Some(source) = source {
            self.delete_owned(&source.id)?;
        }
        Ok(updated_at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!(
                "soraepub-recovery-test-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn input(text: &str) -> ManuscriptInput {
        serde_json::from_value(serde_json::json!({"title":"本","source":text,"creator":"人","identifier":"urn:test:recovery","writing_mode":"vertical_rl","metadata":{"split_at_large_headings":true,"people":[{"name":"人","role":"aut","reading":"ひと"}]}})).unwrap()
    }
    fn write(store: &mut Store, token: &str, r: u64, text: &str) {
        store
            .write(
                "main",
                token,
                r,
                input(text),
                "本.sora".into(),
                3,
                None,
                None,
                &[],
                0,
            )
            .unwrap();
    }
    #[test]
    fn accessibility_backup_uses_generation_two_and_restores_all_fields() {
        let t = Temp::new();
        let root = t.0.join("recovery");
        let mut store = Store::new(root.clone()).unwrap();
        let token = store.begin("main", false).unwrap();
        write(&mut store, &token, 1, "元の本文");
        assert_eq!(store.best(&token).unwrap().unwrap().0.version, 1);
        let mut p = input("元の本文");
        p.metadata.accessibility = serde_json::from_value(serde_json::json!({"access_modes":["textual"],"sufficient_modes":[["textual"]],"features":["tableOfContents"],"hazards":["unknown"],"summary":"未確認の事項"})).unwrap();
        store
            .write(
                "main",
                &token,
                2,
                p.clone(),
                "本".into(),
                3,
                None,
                None,
                &[],
                0,
            )
            .unwrap();
        assert_eq!(store.best(&token).unwrap().unwrap().0.version, 2);
        drop(store);
        let store = Store::new(root).unwrap();
        let candidate = store.scan().candidates.remove(0);
        let restored = store.load(&candidate.id).unwrap();
        assert_eq!(restored.input.metadata, p.metadata);
        assert_eq!(restored.input.source, p.source);
    }
    #[test]
    fn raw_manuscript_settings_and_assets_survive_without_touching_originals() {
        let t = Temp::new();
        let original = t.0.join("original.sora");
        fs::write(&original, b"unchanged").unwrap();
        let images = t.0.join("images");
        fs::create_dir(&images).unwrap();
        fs::write(images.join("outside.png"), [7, 8]).unwrap();
        let mut s = Store::new(t.0.join("recovery")).unwrap();
        let token = s.begin("main", false).unwrap();
        let mut p = input("未閉鎖［＃太字］😀\r\n末尾");
        p.publisher = "出版社".into();
        p.cover_path = Some("unused.png".into());
        p.metadata.colophon.enabled = true;
        p.metadata.colophon.heading.clear();
        let assets = vec![EpubAsset {
            path: "unused.png".into(),
            media_type: "image/png".into(),
            cover: true,
            data: vec![1, 2, 3],
        }];
        s.write(
            "main",
            &token,
            1,
            p.clone(),
            "未保存の本".into(),
            12,
            Some(original.clone()),
            Some(images.clone()),
            &assets,
            1,
        )
        .unwrap();
        s.write(
            "main",
            &token,
            2,
            p.clone(),
            "未保存の本".into(),
            12,
            Some(original.clone()),
            Some(images.clone()),
            &assets,
            1,
        )
        .unwrap();
        assert_eq!(
            fs::read_dir(t.0.join("recovery").join(&token).join("assets"))
                .unwrap()
                .count(),
            1
        );
        drop(s);
        let s = Store::new(t.0.join("recovery")).unwrap();
        let candidate = s.scan().candidates.remove(0);
        assert_eq!(candidate.original_project, Some(original.clone()));
        let loaded = s.load(&candidate.id).unwrap();
        assert_eq!(loaded.input.source, p.source);
        assert_eq!(loaded.input.metadata, p.metadata);
        assert_eq!(loaded.input.publisher, p.publisher);
        assert_eq!(loaded.cursor, 12);
        assert_eq!(loaded.input.assets, assets);
        assert_eq!(loaded.image_folder, Some(images.clone()));
        assert_eq!(fs::read(original).unwrap(), b"unchanged");
        assert_eq!(fs::read(images.join("outside.png")).unwrap(), [7, 8]);
    }
    #[test]
    fn two_generations_and_corrupt_latest_falls_back() {
        let t = Temp::new();
        let root = t.0.join("recovery");
        let mut s = Store::new(root.clone()).unwrap();
        let token = s.begin("main", false).unwrap();
        for n in 1..=3 {
            write(&mut s, &token, n, &format!("第{n}版"))
        }
        assert!(!root.join(&token).join("g-1.json").exists());
        fs::write(root.join(&token).join("g-3.json"), b"broken").unwrap();
        drop(s);
        let s = Store::new(root.clone()).unwrap();
        let c = s.scan().candidates.remove(0);
        assert!(c.previous_generation);
        assert_eq!(s.load(&c.id).unwrap().input.source, "第2版");
        assert!(root.join(token).join("g-3.json").exists());
    }
    #[test]
    fn interrupted_commit_and_failed_saved_marker_keep_last_good_copy() {
        let t = Temp::new();
        let root = t.0.join("recovery");
        let mut s = Store::new(root.clone()).unwrap();
        let token = s.begin("main", false).unwrap();
        write(&mut s, &token, 1, "保全");
        fs::create_dir(root.join(&token).join("g-2.json")).unwrap();
        assert!(s
            .write(
                "main",
                &token,
                2,
                input("失敗"),
                "本".into(),
                0,
                None,
                None,
                &[],
                0
            )
            .is_err());
        assert_eq!(s.best(&token).unwrap().unwrap().0.input.source, "保全");
        fs::create_dir(root.join(&token).join("saved.json")).unwrap();
        assert!(s.saved("main", &token, 1).is_err());
        assert!(root.join(token).join("g-1.json").exists());
    }
    #[test]
    fn save_ack_cannot_erase_newer_edits_and_late_write_cannot_recreate_saved() {
        let t = Temp::new();
        let mut s = Store::new(t.0.join("recovery")).unwrap();
        let token = s.begin("main", false).unwrap();
        write(&mut s, &token, 10, "保存した版");
        write(&mut s, &token, 11, "保存中の追加編集");
        s.saved("main", &token, 10).unwrap();
        assert_eq!(
            s.best(&token).unwrap().unwrap().0.input.source,
            "保存中の追加編集"
        );
        write(&mut s, &token, 9, "遅い応答");
        assert_eq!(s.best(&token).unwrap().unwrap().0.revision, 11);
        s.saved("main", &token, 11).unwrap();
        assert!(s.best(&token).unwrap().is_none());
        write(&mut s, &token, 11, "古い再送");
        assert!(s.best(&token).unwrap().is_none());
    }
    #[test]
    fn running_sessions_are_not_offered_and_deferred_copies_survive_other_books() {
        let t = Temp::new();
        let root = t.0.join("recovery");
        let mut a = Store::new(root.clone()).unwrap();
        let token = a.begin("main", false).unwrap();
        write(&mut a, &token, 1, "別プロセス");
        let mut b = Store::new(root.clone()).unwrap();
        assert!(b.scan().candidates.is_empty());
        drop(a);
        assert_eq!(b.scan().candidates.len(), 1);
        let newer = b.begin("main", false).unwrap();
        write(&mut b, &newer, 1, "新しい本");
        b.finish("main", &newer).unwrap();
        assert_eq!(b.scan().candidates.len(), 1);
        b.discard_candidate(&token).unwrap();
        assert!(b.scan().candidates.is_empty());
    }
    #[test]
    fn restore_claim_survives_crash_before_new_backup_and_moves_only_after_commit() {
        let t = Temp::new();
        let root = t.0.join("recovery");
        let mut a = Store::new(root.clone()).unwrap();
        let old = a.begin("main", false).unwrap();
        write(&mut a, &old, 1, "元の編集");
        drop(a);
        let mut b = Store::new(root.clone()).unwrap();
        let mut restored = b.load(&old).unwrap();
        let pending = b.adopt("main", &mut restored).unwrap();
        assert!(b.scan().candidates.is_empty());
        assert!(root.join(&old).exists());
        drop(b);
        let mut c = Store::new(root.clone()).unwrap();
        assert_eq!(c.scan().candidates.len(), 1);
        let mut loaded = c.load(&old).unwrap();
        let token = c.adopt("main", &mut loaded).unwrap();
        write(&mut c, &token, 2, "復旧後の追加編集");
        assert!(!root.join(old).exists());
        assert!(root.join(pending).exists());
        drop(c);
        let d = Store::new(root).unwrap();
        assert_eq!(d.scan().candidates.len(), 1);
        assert_eq!(d.load(&token).unwrap().input.source, "復旧後の追加編集");
    }
    #[test]
    fn changing_books_retires_token_and_cannot_mix_manuscripts() {
        let t = Temp::new();
        let mut s = Store::new(t.0.join("recovery")).unwrap();
        let first = s.begin("main", false).unwrap();
        write(&mut s, &first, 1, "最初");
        let second = s.begin("main", true).unwrap();
        assert!(s
            .write(
                "main",
                &first,
                20,
                input("遅い旧原稿"),
                "旧".into(),
                0,
                None,
                None,
                &[],
                0
            )
            .is_err());
        write(&mut s, &second, 21, "新原稿");
        assert_eq!(s.best(&second).unwrap().unwrap().0.input.source, "新原稿");
    }
    #[test]
    fn malformed_copy_is_reported_and_paths_outside_store_are_rejected() {
        let t = Temp::new();
        let root = t.0.join("recovery");
        let mut s = Store::new(root.clone()).unwrap();
        let token = s.begin("main", false).unwrap();
        write(&mut s, &token, 1, "原稿");
        fs::write(root.join(&token).join("g-1.json"), b"invalid").unwrap();
        drop(s);
        let s = Store::new(root.clone()).unwrap();
        assert_eq!(s.scan().warnings.len(), 1);
        assert!(root.join(&token).join("g-1.json").exists());
        assert!(s.load("../../source").is_err());
        assert!(s.discard_candidate("../source").is_err());
    }
}
