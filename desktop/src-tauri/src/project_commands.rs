//! 制作ファイルの保存/読込、変換、未保存確認と書類状態の接続。
use crate::{files, project, Documents};
use serde::Serialize;
use soraepub_core::{app, BOOK_CSS};
use std::sync::atomic::Ordering;
use tauri::{Manager, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

#[tauri::command]
pub(crate) async fn preview(input: app::ManuscriptInput) -> Result<app::PreviewOutput, String> {
    tauri::async_runtime::spawn_blocking(move || app::preview(&input).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub(crate) async fn colophon_preview(input: app::ManuscriptInput) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app::colophon_preview(&input).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
fn export_bytes(
    app: &tauri::AppHandle,
    window: &WebviewWindow,
    mut input: app::ManuscriptInput,
) -> Result<Vec<u8>, String> {
    let (root, assets) = {
        let state = app.state::<Documents>();
        let state = state.0.lock().map_err(|e| e.to_string())?;
        let d = state
            .documents
            .get(window.label())
            .ok_or("本を開いてください")?;
        (
            d.images.clone(),
            if d.images.is_none() {
                d.assets.clone()
            } else {
                vec![]
            },
        )
    };
    if let Some(root) = root {
        project::load_references(&mut input, &root)?;
    } else {
        project::merge(&mut input, &assets);
    }
    app::export(&input).map_err(|e| e.to_string())
}
#[tauri::command]
pub(crate) async fn export(
    app: tauri::AppHandle,
    window: WebviewWindow,
    input: app::ManuscriptInput,
) -> Result<Vec<u8>, String> {
    tauri::async_runtime::spawn_blocking(move || export_bytes(&app, &window, input))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub(crate) async fn export_file(
    app: tauri::AppHandle,
    window: WebviewWindow,
    input: app::ManuscriptInput,
) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(selected) = app
            .dialog()
            .file()
            .set_parent(&window)
            .add_filter("EPUB", &["epub"])
            .set_file_name(project::suggested_name(&input.title, "epub"))
            .blocking_save_file()
        else {
            return Ok(false);
        };
        let path = selected.into_path().map_err(|e| e.to_string())?;
        let bytes = export_bytes(&app, &window, input)?;
        files::atomic_write(&path, &bytes).map_err(|e| e.to_string())?;
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub(crate) fn book_css() -> &'static str {
    BOOK_CSS
}

#[tauri::command]
pub(crate) async fn save_file(
    app: tauri::AppHandle,
    window: WebviewWindow,
    kind: String,
    data: Vec<u8>,
    save_as: Option<bool>,
    title: Option<String>,
) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (name, extension) = match kind.as_str() {
            "project" => ("SoraEPUB.sora", "sora"),
            "epub" => ("SoraEPUB.epub", "epub"),
            "text" => ("SoraEPUB.txt", "txt"),
            _ => return Err("保存形式が不正です".into()),
        };
        let name = if kind == "project" {
            project::suggested_name(&project::Project::read(&data)?.input.title, extension)
        } else if kind == "text" {
            project::suggested_name(title.as_deref().unwrap_or_default(), extension)
        } else {
            name.into()
        };
        let previous = if kind == "project" && !save_as.unwrap_or(false) {
            app.state::<Documents>()
                .0
                .lock()
                .map_err(|e| e.to_string())?
                .documents
                .get(window.label())
                .and_then(|d| d.project.clone())
        } else {
            None
        };
        let path = if let Some(path) = previous {
            path
        } else {
            let Some(selected) = app
                .dialog()
                .file()
                .set_parent(&window)
                .add_filter(
                    if kind == "text" {
                        "本文テキスト（UTF-8）"
                    } else {
                        "SoraEPUB"
                    },
                    &[extension],
                )
                .set_file_name(&name)
                .blocking_save_file()
            else {
                return Ok(false);
            };
            selected.into_path().map_err(|e| e.to_string())?
        };
        let mut saved_root = None;
        let data = if kind == "project" {
            let mut p = project::Project::read(&data)?;
            if let Some(d) = app
                .state::<Documents>()
                .0
                .lock()
                .map_err(|e| e.to_string())?
                .documents
                .get(window.label())
            {
                saved_root = project::compact(&mut p, &path, &d.assets, d.images.as_deref())?;
            }
            serde_json::to_vec_pretty(&p).map_err(|e| e.to_string())?
        } else {
            data
        };
        files::atomic_write(&path, &data).map_err(|e| e.to_string())?;
        if kind == "project" {
            app.state::<Documents>()
                .0
                .lock()
                .map_err(|e| e.to_string())?
                .documents
                .entry(window.label().into())
                .or_default()
                .project = Some(path.clone());
            let state = app.state::<Documents>();
            let mut state = state.0.lock().map_err(|e| e.to_string())?;
            let d = state.documents.entry(window.label().into()).or_default();
            d.images = saved_root;
            d.assets.clear();
            d.asset_epoch += 1;
        }
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
pub(crate) struct PickedFile {
    name: String,
    data: Vec<u8>,
    project: Option<project::Project>,
    asset_paths: Vec<String>,
}
#[tauri::command]
pub(crate) async fn open_file(
    app: tauri::AppHandle,
    window: WebviewWindow,
    kind: String,
) -> Result<Option<PickedFile>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let extensions = match kind.as_str() {
            "project" => vec!["sora", "soraepub", "json"],
            "text" => vec!["txt"],
            "book" => vec!["sora", "soraepub", "json", "txt"],
            _ => return Err("読込形式が不正です".into()),
        };
        let Some(selected) = app
            .dialog()
            .file()
            .set_parent(&window)
            .add_filter("SoraEPUB", &extensions)
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let path = selected.into_path().map_err(|e| e.to_string())?;
        let size=std::fs::metadata(&path).map_err(|e|e.to_string())?.len();
        let progress=serde_json::to_string(&format!("読み込んでいます（{:.1}MB）",size as f64/1048576.)).map_err(|e|e.to_string())?;
        let _=window.eval(format!("window.dispatchEvent(new CustomEvent('soraepub-progress',{{detail:{progress}}}))"));
        let mut data = std::fs::read(&path).map_err(|e| e.to_string())?;
        let is_project = kind == "project"
            || path.extension().is_some_and(|e| {
                ["json", "sora", "soraepub"]
                    .iter()
                    .any(|ext| e.to_string_lossy().eq_ignore_ascii_case(ext))
            });
        let mut project = None;
        let mut asset_paths = Vec::new();
        if is_project {
            let _=window.eval("window.dispatchEvent(new CustomEvent('soraepub-progress',{detail:'本文・画像情報を準備しています…'}))");
            let mut p = project::Project::read(&data)?;
            asset_paths = p.input.assets.iter().map(|a| a.path.clone()).collect();
            if p.image_folder.is_some(){asset_paths=project::referenced(&p.input)?;}
            let state = app.state::<Documents>();
            let mut state = state.0.lock().map_err(|e| e.to_string())?;
            let d = state.documents.entry(window.label().into()).or_default();
            d.pending_images=p.image_folder.as_ref().map(|f|path.parent().unwrap().join(f));
            d.pending = Some(path.clone());
            d.pending_assets = std::mem::take(&mut p.input.assets);
            project = Some(p);
            data.clear();
        }
        Ok(Some(PickedFile {
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
            data,
            project,
            asset_paths,
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub(crate) async fn confirm_discard(
    app: tauri::AppHandle,
    window: WebviewWindow,
) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .message("未保存の編集があります。保存せず終了しますか？")
            .title(window.title().unwrap_or_else(|_| "SoraEPUB".into()))
            .parent(&window)
            .buttons(MessageDialogButtons::OkCancelCustom(
                "保存せず終了".into(),
                "戻る".into(),
            ))
            .blocking_show()
    })
    .await
    .map_err(|e| e.to_string())
}
#[tauri::command]
pub(crate) async fn confirm_replace(
    app: tauri::AppHandle,
    window: WebviewWindow,
    kind: String,
) -> Result<bool, String> {
    if !["project", "text"].contains(&kind.as_str()) {
        return Err("読込形式が不正です".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .message("未保存の編集を置き換えますか？")
            .title(window.title().unwrap_or_else(|_| "SoraEPUB".into()))
            .parent(&window)
            .buttons(MessageDialogButtons::OkCancelCustom(
                "置き換える".into(),
                "戻る".into(),
            ))
            .blocking_show()
    })
    .await
    .map_err(|e| e.to_string())
}
#[tauri::command]
pub(crate) async fn confirm_replace_all(
    app: tauri::AppHandle,
    window: WebviewWindow,
    count: usize,
) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .message(format!(
                "この書類の{count}件をすべて置換しますか？\n元に戻すで一度に取り消せます。"
            ))
            .title("すべて置換")
            .parent(&window)
            .buttons(MessageDialogButtons::OkCancelCustom(
                "置換する".into(),
                "戻る".into(),
            ))
            .blocking_show()
    })
    .await
    .map_err(|e| e.to_string())
}
#[tauri::command]
pub(crate) fn accept_project(app: tauri::AppHandle, window: WebviewWindow) -> Result<(), String> {
    app.state::<Documents>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .accept(window.label());
    Ok(())
}
#[tauri::command]
pub(crate) fn reset_save_path(app: tauri::AppHandle, window: WebviewWindow) -> Result<(), String> {
    app.state::<Documents>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .reset(window.label());
    Ok(())
}
#[tauri::command]
pub(crate) fn document_title(
    app: tauri::AppHandle,
    window: WebviewWindow,
    title: String,
) -> Result<(), String> {
    app.state::<Documents>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .documents
        .entry(window.label().into())
        .or_default();
    if let Some(w) = app.get_webview_window(&format!("preview-{}", window.label())) {
        let _ = w.set_title(&format!("{} — プレビュー", title));
    }
    window
        .set_title(&format!("{} — SoraEPUB", title))
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub(crate) fn new_document(app: tauri::AppHandle) -> Result<String, String> {
    if app
        .state::<Documents>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .quitting
        .is_some()
    {
        return Err("終了確認を完了してください".into());
    }
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let label = format!("document-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    tauri::WebviewWindowBuilder::new(&app, &label, tauri::WebviewUrl::App("index.html".into()))
        .disable_drag_drop_handler()
        .title("名称未設定 — SoraEPUB")
        .inner_size(1440., 940.)
        .min_inner_size(1100., 700.)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(label)
}
