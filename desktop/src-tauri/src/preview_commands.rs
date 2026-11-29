//! 別窓プレビューと所有書類の対応、リンクと原稿への移動。
use crate::{workspace, Documents};
use tauri::{Manager, WebviewWindow};

#[tauri::command]
pub(crate) fn publish_preview(
    app: tauri::AppHandle,
    window: WebviewWindow,
    html: String,
    page: usize,
    count: usize,
) -> Result<(), String> {
    app.state::<Documents>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .documents
        .entry(window.label().into())
        .or_default()
        .preview = Some(workspace::PreviewPage { html, page, count });
    Ok(())
}
#[tauri::command]
pub(crate) fn open_external(url: String) -> Result<(), String> {
    if !soraepub_core::links::valid_external_url(&url) {
        return Err("HTTP(S)のURLを指定してください".into());
    }
    launch_external(&url)
}

#[cfg(target_os = "windows")]
fn launch_external(url: &str) -> Result<(), String> {
    use std::{ffi::c_void, os::windows::ffi::OsStrExt, ptr};
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            window: *mut c_void,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show: i32,
        ) -> *mut c_void;
    }
    let url: Vec<u16> = std::ffi::OsStr::new(url)
        .encode_wide()
        .chain(Some(0))
        .collect();
    // 検証済みHTTP(S) URLを既定アプリへ渡す。コマンドシェルを経由しない。
    let result = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            ptr::null(),
            url.as_ptr(),
            ptr::null(),
            ptr::null(),
            1,
        )
    };
    if result as isize > 32 {
        Ok(())
    } else {
        Err("既定のブラウザで開けませんでした".into())
    }
}

#[cfg(not(target_os = "windows"))]
fn launch_external(url: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut c = std::process::Command::new("/usr/bin/open");
        c.arg("--");
        c
    };
    #[cfg(not(target_os = "macos"))]
    let mut command = std::process::Command::new("xdg-open");
    let status = command.arg(url).status().map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("既定のブラウザで開けませんでした".into())
    }
}
#[tauri::command]
pub(crate) fn open_preview(app: tauri::AppHandle, window: WebviewWindow) -> Result<(), String> {
    let label = format!("preview-{}", window.label());
    if let Some(w) = app.get_webview_window(&label) {
        return w.set_focus().map_err(|e| e.to_string());
    }
    tauri::WebviewWindowBuilder::new(
        &app,
        &label,
        tauri::WebviewUrl::App("preview-window.html".into()),
    )
    .title(format!(
        "{} — プレビュー",
        window.title().unwrap_or_default()
    ))
    .inner_size(680., 860.)
    .min_inner_size(450., 500.)
    .build()
    .map_err(|e| e.to_string())?;
    Ok(())
}
#[tauri::command]
pub(crate) fn preview_ready(
    app: tauri::AppHandle,
    window: WebviewWindow,
    writing_mode: String,
    images: usize,
) -> Result<(), String> {
    app.state::<Documents>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .documents
        .entry(preview_owner(&window)?.into())
        .or_default()
        .detached = Some((writing_mode, images));
    Ok(())
}
fn preview_owner(window: &WebviewWindow) -> Result<&str, String> {
    window
        .label()
        .strip_prefix("preview-")
        .ok_or("プレビューウィンドウではありません".into())
}
#[tauri::command]
pub(crate) fn preview_snapshot(
    app: tauri::AppHandle,
    window: WebviewWindow,
) -> Result<Option<workspace::PreviewPage>, String> {
    let state = app.state::<Documents>();
    let state = state.0.lock().map_err(|e| e.to_string())?;
    Ok(state
        .documents
        .get(preview_owner(&window)?)
        .and_then(|d| d.preview.clone()))
}
#[tauri::command]
pub(crate) fn preview_action(
    app: tauri::AppHandle,
    window: WebviewWindow,
    action: String,
) -> Result<(), String> {
    let id = match action.as_str() {
        "previous" => "previousPage",
        "next" => "nextPage",
        _ => return Err("操作が不正です".into()),
    };
    if let Some(w) = app.get_webview_window(preview_owner(&window)?) {
        w.eval(format!("document.getElementById('{id}').click()"))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
#[tauri::command]
pub(crate) fn preview_source(
    app: tauri::AppHandle,
    window: WebviewWindow,
    line: usize,
) -> Result<(), String> {
    if let Some(w) = app.get_webview_window(preview_owner(&window)?) {
        w.eval(format!(
            "window.dispatchEvent(new CustomEvent('soraepub-source',{{detail:{line}}}))"
        ))
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}
