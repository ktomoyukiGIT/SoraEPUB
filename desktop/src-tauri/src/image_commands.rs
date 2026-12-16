//! 画像フォルダの選択、参照画像の読込と警告。
use crate::{files, Documents};
use tauri::{Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub(crate) async fn read_project_image(
    app: tauri::AppHandle,
    window: WebviewWindow,
    path: String,
) -> Result<tauri::ipc::Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Documents>();
        let state = state.0.lock().map_err(|e| e.to_string())?;
        let d = state
            .documents
            .get(window.label())
            .ok_or("本を開いてください")?;
        if let Some(root) = &d.images {
            let root = root.clone();
            drop(state);
            return crate::files::load_external(&root, &path)
                .map(tauri::ipc::Response::new)
                .map_err(|e| format!("画像を読めません：{path}（{e}）"));
        }
        let data = d
            .assets
            .iter()
            .find(|a| a.path == path)
            .ok_or("画像がありません")?
            .data
            .clone();
        Ok(tauri::ipc::Response::new(data))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub(crate) fn image_warnings(
    app: tauri::AppHandle,
    window: WebviewWindow,
    paths: Vec<String>,
) -> Result<Vec<String>, String> {
    let state = app.state::<Documents>();
    let state = state.0.lock().map_err(|e| e.to_string())?;
    let Some(d) = state.documents.get(window.label()) else {
        return Ok(vec![]);
    };
    let mut warnings = Vec::new();
    if let Some(root) = &d.images {
        if std::fs::read_dir(root).is_err() {
            return Ok(vec![
                "画像フォルダが見つからないか、開けません。画像フォルダを選び直してください".into(),
            ]);
        }
        for path in paths {
            if let Err(e) = files::image_path(root, &path, 64 * 1024 * 1024) {
                warnings.push(format!(
                    "画像を読めません：{path}（{e}）。画像フォルダを選び直してください"
                ));
            }
        }
    } else {
        for path in paths {
            if !d.assets.iter().any(|a| a.path == path) {
                warnings.push(format!(
                    "画像を読めません：{path}。画像フォルダを選んでください"
                ));
            }
        }
    }
    Ok(warnings)
}
#[tauri::command]
pub(crate) fn current_image_folder(
    app: tauri::AppHandle,
    window: WebviewWindow,
) -> Result<Option<String>, String> {
    let state = app.state::<Documents>();
    let state = state.0.lock().map_err(|e| e.to_string())?;
    Ok(state
        .documents
        .get(window.label())
        .and_then(|d| d.images.as_ref())
        .map(|p| p.to_string_lossy().into_owned()))
}
// 名前とサイズだけを列挙する。制作ファイルに未参照の画像も表紙候補に含める。
#[tauri::command]
pub(crate) async fn list_project_images(
    app: tauri::AppHandle,
    window: WebviewWindow,
) -> Result<files::PickedImages, String> {
    let (root, files) = {
        let state = app.state::<Documents>();
        let state = state.0.lock().map_err(|e| e.to_string())?;
        let d = state
            .documents
            .get(window.label())
            .ok_or("本を開いてください")?;
        (
            d.images.clone(),
            d.assets
                .iter()
                .map(|a| files::ImageFile {
                    path: a.path.clone(),
                    size: a.data.len() as u64,
                })
                .collect(),
        )
    };
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(root) = root {
            files::read_images(&root).map_err(|e| format!("画像フォルダを開けません：{e}"))
        } else {
            Ok(files::PickedImages { files, skipped: 0 })
        }
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub(crate) async fn image_folder(
    app: tauri::AppHandle,
    window: WebviewWindow,
) -> Result<Option<files::PickedImages>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = app
            .state::<Documents>()
            .0
            .lock()
            .map_err(|e| e.to_string())?
            .documents
            .get(window.label())
            .and_then(|d| d.images.clone());
        let mut picker = app
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("画像フォルダを選ぶ");
        if let Some(root) = root.filter(|p| p.is_dir()) {
            picker = picker.set_directory(root);
        }
        let Some(selected) = picker.blocking_pick_folder() else {
            return Ok(None);
        };
        let path = selected.into_path().map_err(|e| e.to_string())?;
        let result = files::read_images(&path).map_err(|e| e.to_string())?;
        app.state::<Documents>()
            .0
            .lock()
            .map_err(|e| e.to_string())?
            .documents
            .entry(window.label().into())
            .or_default()
            .images = Some(path);
        Ok(Some(result))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub(crate) async fn read_image(
    app: tauri::AppHandle,
    window: WebviewWindow,
    path: String,
) -> Result<Vec<u8>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = app
            .state::<Documents>()
            .0
            .lock()
            .map_err(|e| e.to_string())?
            .documents
            .get(window.label())
            .and_then(|d| d.images.clone())
            .ok_or("画像フォルダを選択してください")?;
        files::load_image(&root, &path).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
