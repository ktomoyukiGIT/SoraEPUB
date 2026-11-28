//! 復旧ストアと専用画面の接続。通常の.sora保存処理とは分ける。
use crate::{recovery::Store, Documents, SmokeMode};
use serde_json::{json, Value};
use std::sync::Mutex;
use tauri::{Manager, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogResult};
#[derive(Default)]
pub struct RecoveryState(Mutex<Option<Store>>);
fn with_store<T>(
    app: &tauri::AppHandle,
    f: impl FnOnce(&mut Store) -> Result<T, String>,
) -> Result<T, String> {
    let state = app.state::<RecoveryState>();
    let mut guard = state.0.lock().map_err(|e| e.to_string())?;
    if guard.is_none() {
        let directory = if app.state::<SmokeMode>().0 {
            std::env::var_os("SORAEPUB_TEST_RECOVERY_DIR")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| {
                    std::env::temp_dir()
                        .join(format!("soraepub-recovery-smoke-{}", std::process::id()))
                })
        } else {
            app.path()
                .app_local_data_dir()
                .map_err(|e| e.to_string())?
                .join("recovery")
        };
        *guard = Some(Store::new(directory)?);
    }
    f(guard.as_mut().unwrap())
}
#[tauri::command]
pub async fn recovery_init(app: tauri::AppHandle, window: WebviewWindow) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move||with_store(&app,|store|{
        let token=store.begin(window.label(),false)?;let scan=store.scan();Ok(json!({"enabled":true,"token":token,"pending":!scan.candidates.is_empty(),"warnings":scan.warnings}))
    })).await.map_err(|e|e.to_string())?
}
#[tauri::command]
pub async fn recovery_begin(
    app: tauri::AppHandle,
    window: WebviewWindow,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        with_store(&app, |s| s.begin(window.label(), true))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn recovery_save(
    app: tauri::AppHandle,
    window: WebviewWindow,
    token: String,
    revision: u64,
    input: soraepub_core::app::ManuscriptInput,
    name: String,
    cursor: usize,
) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Documents>();
        let mut documents = state.0.lock().map_err(|e| e.to_string())?;
        let doc = documents
            .documents
            .entry(window.label().into())
            .or_default();
        with_store(&app, |store| {
            store.write(
                window.label(),
                &token,
                revision,
                input,
                name,
                cursor,
                doc.project.clone(),
                doc.images.clone(),
                &doc.assets,
                doc.asset_epoch,
            )
        })
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn recovery_saved(
    app: tauri::AppHandle,
    window: WebviewWindow,
    token: String,
    revision: u64,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        with_store(&app, |s| s.saved(window.label(), &token, revision))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn recovery_finish(
    app: tauri::AppHandle,
    window: WebviewWindow,
    token: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        with_store(&app, |s| s.finish(window.label(), &token))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn recovery_prompt(
    app: tauri::AppHandle,
    window: WebviewWindow,
    all: bool,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move||{
        let scan=with_store(&app,|s|Ok(s.scan()))?;
        if scan.candidates.is_empty()&&!scan.warnings.is_empty(){return Err(scan.warnings.join("\n"))}
        for candidate in scan.candidates {
            let path=candidate.original_project.as_ref().map(|p|p.display().to_string()).unwrap_or_else(||"まだ保存していない原稿".into());
            // 日時はOS側の表示形式を独立した関数で生成（テストでも同じUTC値を使う）。
            let time=timestamp(candidate.updated_at);
            let previous=if candidate.previous_generation{"\n最新のコピーを読めないため、直前のコピーを使います。"}else{""};
            let message=format!("保存されていない編集が見つかりました。復旧しますか？\n\n{}\n{}\n作業バックアップ：{}{}\n\n復旧した内容は未保存の別原稿として開きます。",candidate.name,path,time,previous);
            eprintln!("SORAEPUB_RECOVERY_PROMPT {}",candidate.id);
            let result=app.dialog().message(message).title("原稿の復旧").parent(&window).buttons(MessageDialogButtons::YesNoCancelCustom("復旧する".into(),"破棄する".into(),"あとで".into())).blocking_show_with_result();
            match result {
                MessageDialogResult::Yes=>return Ok(Some(candidate.id)),
                MessageDialogResult::No=>with_store(&app,|s|s.discard_candidate(&candidate.id))?,
                MessageDialogResult::Custom(s) if s=="復旧する"=>return Ok(Some(candidate.id)),
                MessageDialogResult::Custom(s) if s=="破棄する"=>with_store(&app,|s|s.discard_candidate(&candidate.id))?,
                _=>if !all {break},
            }
        }
        Ok(None)
    }).await.map_err(|e|e.to_string())?
}
fn timestamp(ms: u64) -> String {
    // GUIとは独立して原時刻を明記する。日本語版の日時はJSTで明示する。
    let seconds = ms / 1000 + 9 * 3600;
    let z = (seconds / 86400) as i64 + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1
    };
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} JST",
        seconds / 3600 % 24,
        seconds / 60 % 60,
        seconds % 60
    )
}
#[tauri::command]
pub async fn recovery_restore(
    app: tauri::AppHandle,
    window: WebviewWindow,
    id: String,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move||{
        let state=app.state::<Documents>();let mut documents=state.0.lock().map_err(|e|e.to_string())?;
        with_store(&app,|store|{
            let mut loaded=store.load(&id)?;let token=store.adopt(window.label(),&mut loaded)?;
            let doc=documents.documents.entry(window.label().into()).or_default();
            doc.project=None;doc.pending=None;doc.pending_images=None;doc.pending_assets.clear();doc.images=loaded.image_folder;doc.assets=std::mem::take(&mut loaded.input.assets);doc.asset_epoch+=1;
            let asset_paths:Vec<_>=doc.assets.iter().map(|a|a.path.clone()).collect();
            Ok(json!({"token":token,"input":loaded.input,"name":loaded.name,"cursor":loaded.cursor,"asset_paths":asset_paths}))
        })
    }).await.map_err(|e|e.to_string())?
}
#[cfg(test)]
mod tests {
    #[test]
    fn timestamp_has_explicit_timezone() {
        assert_eq!(super::timestamp(0), "1970-01-01 09:00:00 JST");
    }
}
