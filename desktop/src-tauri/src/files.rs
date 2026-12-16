use serde::Serialize;
use std::{
    fs,
    io::{self, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};
pub const IMAGE_LIMIT: usize = 64 * 1024 * 1024;
static SEQUENCE: AtomicU64 = AtomicU64::new(0);
pub fn atomic_write(path: &Path, data: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("保存先フォルダがありません"))?;
    let temp = parent.join(format!(
        ".soraepub-save-{}-{}",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let result = (|| {
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
#[derive(Serialize)]
pub struct ImageFile {
    pub path: String,
    pub size: u64,
}
#[derive(Serialize)]
pub struct PickedImages {
    pub files: Vec<ImageFile>,
    pub skipped: usize,
}
pub fn read_images(root: &Path) -> io::Result<PickedImages> {
    fn walk(root: &Path, dir: &Path, result: &mut PickedImages) -> io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let path = entry.path();
            if kind.is_symlink() {
                result.skipped += 1;
                continue;
            }
            if kind.is_dir() {
                walk(root, &path, result)?;
                continue;
            }
            let extension = path
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            if !["png", "jpg", "jpeg", "gif"].contains(&extension.as_str()) {
                continue;
            }
            let relative = path
                .strip_prefix(root)
                .map_err(io::Error::other)?
                .to_string_lossy()
                .replace('\\', "/");
            if !relative.split('/').all(|p| {
                !p.is_empty()
                    && p != "."
                    && p != ".."
                    && p.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
            }) || entry.metadata()?.len() > IMAGE_LIMIT as u64
            {
                result.skipped += 1;
                continue;
            }
            result.files.push(ImageFile {
                path: relative,
                size: entry.metadata()?.len(),
            });
        }
        Ok(())
    }
    let mut result = PickedImages {
        files: vec![],
        skipped: 0,
    };
    walk(root, root, &mut result)?;
    result.files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(result)
}
pub fn load_image(root: &Path, relative: &str) -> io::Result<Vec<u8>> {
    load_limit(root, relative, IMAGE_LIMIT)
}
pub fn load_external(root: &Path, relative: &str) -> io::Result<Vec<u8>> {
    load_limit(root, relative, IMAGE_LIMIT)
}
pub fn image_path(root: &Path, relative: &str, limit: usize) -> io::Result<std::path::PathBuf> {
    if !relative.split('/').all(|p| {
        !p.is_empty()
            && p != "."
            && p != ".."
            && p.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    }) {
        return Err(io::Error::other("画像参照名が不正です"));
    }
    let extension = relative
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !["png", "jpg", "jpeg", "gif"].contains(&extension.as_str()) {
        return Err(io::Error::other("未対応の画像形式です"));
    }
    let root = root.canonicalize()?;
    let path = root.join(relative).canonicalize()?;
    if !path.starts_with(&root) {
        return Err(io::Error::other("画像フォルダの外部は参照できません"));
    }
    if fs::metadata(&path)?.len() > limit as u64 {
        return Err(io::Error::other(format!(
            "画像サイズは{}MB以下にしてください",
            limit / 1024 / 1024
        )));
    }
    Ok(path)
}
fn load_limit(root: &Path, relative: &str, limit: usize) -> io::Result<Vec<u8>> {
    let data = fs::read(image_path(root, relative, limit)?)?;
    if data.len() > limit {
        return Err(io::Error::other(format!(
            "画像サイズは{}MB以下にしてください",
            limit / 1024 / 1024
        )));
    }
    Ok(data)
}
#[cfg(test)]
mod tests {
    use super::*;
    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    struct Folder {
        path: std::path::PathBuf,
        _guard: std::sync::MutexGuard<'static, ()>,
    }
    impl Folder {
        fn new() -> Self {
            let guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let path = std::env::temp_dir().join(format!(
                "soraepub-files-{}-{}",
                std::process::id(),
                SEQUENCE.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self {
                path,
                _guard: guard,
            }
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
    #[test]
    fn image_candidates_and_reads_share_the_same_limit() {
        let root = Folder::new();
        let path = root.path.join("large.png");
        let file = fs::File::create(&path).unwrap();
        file.set_len(6 * 1024 * 1024).unwrap();
        assert_eq!(read_images(&root.path).unwrap().files.len(), 1);
        assert_eq!(
            load_external(&root.path, "large.png").unwrap().len(),
            6 * 1024 * 1024
        );
        file.set_len(IMAGE_LIMIT as u64 + 1).unwrap();
        assert!(read_images(&root.path).unwrap().files.is_empty());
        assert!(load_external(&root.path, "large.png").is_err());
    }
    #[test]
    fn save_replaces_only_after_complete_write_and_preserves_other_files() {
        let root = Folder::new();
        let target = root.path.join("book.json");
        fs::write(&target, b"old").unwrap();
        fs::write(root.path.join("other"), b"other").unwrap();
        atomic_write(&target, b"new").unwrap();
        assert_eq!(fs::read(target).unwrap(), b"new");
        assert_eq!(fs::read(root.path.join("other")).unwrap(), b"other");
        assert_eq!(fs::read_dir(&root.path).unwrap().count(), 2);
    }
    #[test]
    fn preexisting_temporary_name_is_never_removed() {
        let root = Folder::new();
        let next = SEQUENCE.load(Ordering::Relaxed);
        let temp = root
            .path
            .join(format!(".soraepub-save-{}-{}", std::process::id(), next));
        fs::write(&temp, b"unrelated").unwrap();
        let _ = atomic_write(&root.path.join("book"), b"data");
        assert_eq!(fs::read(temp).unwrap(), b"unrelated");
    }
    #[test]
    fn rejects_outside_or_non_image_reads() {
        let root = Folder::new();
        fs::write(root.path.join("a.png"), b"image").unwrap();
        assert_eq!(load_image(&root.path, "a.png").unwrap(), b"image");
        assert!(load_image(&root.path, "../a.png").is_err());
        assert!(load_image(&root.path, "note.txt").is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/etc/passwd", root.path.join("out.png")).unwrap();
            assert!(load_image(&root.path, "out.png").is_err());
        }
    }
    #[test]
    fn failed_destination_keeps_originals_and_removes_temp() {
        let root = Folder::new();
        let target = root.path.join("folder");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("original"), b"keep").unwrap();
        assert!(atomic_write(&target, b"new").is_err());
        assert_eq!(fs::read(target.join("original")).unwrap(), b"keep");
        assert_eq!(fs::read_dir(&root.path).unwrap().count(), 1);
    }
    #[test]
    fn folder_keeps_relative_names_and_skips_symlinks_and_invalid_paths() {
        let root = Folder::new();
        fs::create_dir(root.path.join("art")).unwrap();
        fs::write(root.path.join("art/a.png"), b"image").unwrap();
        fs::write(root.path.join("bad name.png"), b"image").unwrap();
        fs::write(root.path.join("note.txt"), b"text").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc/passwd", root.path.join("link.png")).unwrap();
        let result = read_images(&root.path).unwrap();
        assert_eq!(result.files.len(), 1);
        assert_eq!(result.files[0].path, "art/a.png");
        assert!(result.skipped >= 1);
    }
}
