//! 専用の空プロセスで使う試験コマンドと試験スクリプトの起動。
//! 通常起動ではコマンド冒頭のモード確認で拒否する。
use crate::project_commands::new_document;
use crate::{files, geometry, project, AllowExit, Documents};
use std::sync::atomic::Ordering;
use tauri::{Manager, State, Webview, WebviewWindow};

pub(crate) struct SmokeMode(pub(crate) bool);
#[tauri::command]
pub(crate) fn smoke_report(
    app: tauri::AppHandle,
    mode: State<'_, SmokeMode>,
    mut report: serde_json::Value,
) -> Result<(), String> {
    if !mode.0 {
        return Err("試験モードではありません".into());
    }
    if let Some(epub) = report.as_object_mut().and_then(|obj| obj.remove("epub")) {
        if let Some(path) = std::env::var_os("SORAEPUB_SMOKE_EPUB") {
            let bytes: Vec<u8> = serde_json::from_value(epub).map_err(|e| e.to_string())?;
            files::atomic_write(std::path::Path::new(&path), &bytes).map_err(|e| e.to_string())?;
        }
    }
    println!("SORAEPUB_SMOKE_REPORT {}", report);
    app.state::<AllowExit>().0.store(true, Ordering::SeqCst);
    app.exit(
        if report.get("ok").and_then(|v| v.as_bool()) == Some(true) {
            0
        } else {
            1
        },
    );
    Ok(())
}
// 専用プロセスのダミー書類だけを検証する。通常起動では拒否する。
#[tauri::command]
pub(crate) fn smoke_workspace(
    app: tauri::AppHandle,
    window: WebviewWindow,
    mode: State<'_, SmokeMode>,
    action: String,
    target: Option<String>,
) -> Result<serde_json::Value, String> {
    if !mode.0 {
        return Err("試験モードではありません".into());
    }
    match action.as_str() {
        "recovery-phase" => {
            let expected = std::env::var_os("SORAEPUB_TEST_RECOVERY_EXPECT")
                .map(|p| {
                    std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| {
                        serde_json::from_slice::<serde_json::Value>(&b).map_err(|e| e.to_string())
                    })
                })
                .transpose()?;
            Ok(
                serde_json::json!({"phase":std::env::var("SORAEPUB_TEST_RECOVERY_PHASE").unwrap_or_default(),"expected":expected}),
            )
        }
        "recovery-report" => {
            let path =
                std::env::var_os("SORAEPUB_TEST_RECOVERY_REPORT").ok_or("復旧試験の保存先なし")?;
            let report: serde_json::Value =
                serde_json::from_str(&target.ok_or("試験結果なし")?).map_err(|e| e.to_string())?;
            files::atomic_write(
                std::path::Path::new(&path),
                &serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            Ok(serde_json::json!(true))
        }
        "geometry-phase" => Ok(serde_json::json!(std::env::var(
            "SORAEPUB_TEST_GEOMETRY_PHASE"
        )
        .unwrap_or_default())),
        "geometry-set" => {
            if std::env::var_os("SORAEPUB_TEST_GEOMETRY").is_none() {
                return Err("試験窓設定の指定なし".into());
            }
            window
                .set_size(tauri::LogicalSize::new(1200., 800.))
                .map_err(|e| e.to_string())?;
            window
                .set_position(tauri::LogicalPosition::new(80., 80.))
                .map_err(|e| e.to_string())?;
            geometry::save(&window.as_ref().window());
            Ok(serde_json::json!(true))
        }
        "geometry-save" => {
            if std::env::var_os("SORAEPUB_TEST_GEOMETRY").is_none() {
                return Err("試験窓設定なし".into());
            }
            geometry::save(&window.as_ref().window());
            Ok(serde_json::json!(true))
        }
        "geometry-get" => {
            let p = window.outer_position().map_err(|e| e.to_string())?;
            let s = window.inner_size().map_err(|e| e.to_string())?;
            Ok(serde_json::json!({"x":p.x,"y":p.y,"width":s.width,"height":s.height}))
        }
        "progress" => {
            println!("SORAEPUB_TEST_STAGE {}", target.unwrap_or_default());
            Ok(serde_json::json!(true))
        }
        "load-user-project" | "load-saved-project" => {
            let path = std::path::PathBuf::from(
                std::env::var_os(if action == "load-saved-project" {
                    "SORAEPUB_SMOKE_PROJECT"
                } else {
                    "SORAEPUB_TEST_PROJECT"
                })
                .ok_or("試験原稿の指定なし")?,
            );
            let mut p = project::Project::read(&std::fs::read(&path).map_err(|e| e.to_string())?)?;
            let paths: Vec<_> = if p.image_folder.is_some() {
                project::referenced(&p.input)?
            } else {
                p.input.assets.iter().map(|a| a.path.clone()).collect()
            };
            let state = app.state::<Documents>();
            let mut state = state.0.lock().map_err(|e| e.to_string())?;
            let d = state.documents.entry(window.label().into()).or_default();
            d.pending_images = p
                .image_folder
                .as_ref()
                .map(|f| path.parent().unwrap().join(f));
            d.pending = Some(path);
            d.pending_assets = std::mem::take(&mut p.input.assets);
            Ok(
                serde_json::json!({"name":"保存再開.sora","project":p,"asset_paths":paths,"data":[]}),
            )
        }
        "copy-roundtrip" => {
            let destination =
                std::env::var_os("SORAEPUB_TEST_ROUNDTRIP").ok_or("試験出力先なし")?;
            let state = app.state::<Documents>();
            let state = state.0.lock().map_err(|e| e.to_string())?;
            let source = state
                .documents
                .get(window.label())
                .and_then(|d| d.project.as_ref())
                .ok_or("試験保存なし")?;
            std::fs::copy(source, destination).map_err(|e| e.to_string())?;
            Ok(serde_json::json!(true))
        }
        "seed-cover-images" => {
            let root =
                std::env::temp_dir().join(format!("soraepub-cover-test-{}", std::process::id()));
            std::fs::create_dir_all(root.join("art")).map_err(|e| e.to_string())?;
            let data=b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff\x21\xf9\x04\x01\x00\x00\x00\x00\x2c\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02\x44\x01\x00\x3b";
            for name in ["cover.gif", "art/other.gif"] {
                std::fs::write(root.join(name), data).map_err(|e| e.to_string())?;
            }
            std::fs::write(root.join("broken.png"), b"not an image").map_err(|e| e.to_string())?;
            app.state::<Documents>()
                .0
                .lock()
                .map_err(|e| e.to_string())?
                .documents
                .entry(window.label().into())
                .or_default()
                .images = Some(root.clone());
            Ok(serde_json::json!(root))
        }
        "clear-cover-images" => {
            let state = app.state::<Documents>();
            let mut state = state.0.lock().map_err(|e| e.to_string())?;
            let d = state.documents.entry(window.label().into()).or_default();
            let expected =
                std::env::temp_dir().join(format!("soraepub-cover-test-{}", std::process::id()));
            if d.images.as_ref() != Some(&expected) {
                return Err("試験フォルダが一致しません".into());
            }
            d.images = None;
            drop(state);
            std::fs::remove_dir_all(expected).map_err(|e| e.to_string())?;
            Ok(serde_json::json!(true))
        }
        "seed-save" => {
            let path =
                std::env::var_os("SORAEPUB_SMOKE_PROJECT").ok_or("試験保存先がありません")?;
            let path = std::path::PathBuf::from(path);
            files::atomic_write(&path, b"seed").map_err(|e| e.to_string())?;
            app.state::<Documents>()
                .0
                .lock()
                .map_err(|e| e.to_string())?
                .documents
                .entry(window.label().into())
                .or_default()
                .project = Some(path);
            Ok(serde_json::json!(true))
        }
        "request-close" => {
            // OSの閉じるボタンと同じ終了要求。試験モードだけで受け付ける。
            window.close().map_err(|e| e.to_string())?;
            Ok(serde_json::json!(true))
        }
        "new" => {
            let label = new_document(app.clone())?;
            Ok(serde_json::json!(label))
        }
        "inspect" => {
            let state = app.state::<Documents>();
            let state = state.0.lock().map_err(|e| e.to_string())?;
            let rows:Vec<_>=state.documents.iter().map(|(label,doc)|serde_json::json!({"label":label,"hasSavePath":doc.project.is_some(),"hasImages":doc.images.is_some(),"childText":doc.preview.as_ref().map(|p|p.html.contains("別の書類だけの本文")).unwrap_or(false),"detached":doc.detached})).collect();
            Ok(serde_json::json!(rows))
        }
        "close-child" => {
            let label = target.ok_or("対象がありません")?;
            if !label.starts_with("document-") {
                return Err("試験用の子書類だけを閉じられます".into());
            }
            if let Some(w) = app.get_webview_window(&label) {
                w.destroy().map_err(|e| e.to_string())?
            }
            Ok(serde_json::json!(true))
        }
        _ => Err("試験操作が不正です".into()),
    }
}

pub(crate) fn on_page_load(
    window: &Webview<tauri::Wry>,
    payload: &tauri::webview::PageLoadPayload<'_>,
    smoke: bool,
    recovery_test: bool,
) {
    if recovery_test
        && window.label() == "main"
        && matches!(payload.event(), tauri::webview::PageLoadEvent::Finished)
    {
        let _ = window.eval("import('/recovery-native-test.mjs').catch(e=>console.error(e))");
    }
    if smoke
        && window.label().starts_with("document-")
        && matches!(payload.event(), tauri::webview::PageLoadEvent::Finished)
    {
        let _=window.eval("const wait=setInterval(()=>{const t=document.getElementById('source');if(t&&document.getElementById('annotationButton')){clearInterval(wait);t.value='別の書類だけの本文';t.dispatchEvent(new Event('input',{bubbles:true}));}},50)");
    }
    if smoke
        && window.label() == "main"
        && matches!(payload.event(), tauri::webview::PageLoadEvent::Finished)
    {
        // 保存ダイアログを含む専用試験。通常起動には適用しない。
        if std::env::var_os("SORAEPUB_TEST_EXPORT").is_some() {
            let _ = window.eval("import('/export-native-test.mjs').catch(error => window.__TAURI__.core.invoke('smoke_report', {report: {ok:false,error:String(error)}}))");
            return;
        }
        let _=window.eval("import('/desktop-smoke.mjs').catch(error=>{window.__desktopSmokeError=String(error);if(window.__TAURI__)window.__TAURI__.core.invoke('smoke_report',{report:{ok:false,error:String(error)}});})");
        let debug = window.clone();
        std::thread::spawn(move || {
            for _ in 0..3 {
                std::thread::sleep(std::time::Duration::from_secs(2));
                let _=debug.eval_with_callback("JSON.stringify({url:location.href,ready:document.readyState,tauri:typeof window.__TAURI__,status:document.querySelector('#status')?.textContent,runtime:document.querySelector('#runtimeLabel')?.textContent,error:window.__desktopSmokeError,scripts:[...document.scripts].map(s=>s.src)})",|result|eprintln!("SORAEPUB_BOOT_STATE {result}"));
            }
        });
    }
}
