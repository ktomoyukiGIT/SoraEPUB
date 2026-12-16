#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod files;
mod fonts;
mod geometry;
mod image_commands;
mod menu;
mod preview_commands;
mod project;
mod project_commands;
mod recovery;
mod recovery_commands;
mod smoke;
mod workspace;
use smoke::SmokeMode;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use tauri::{Manager, WebviewWindow};
#[derive(Default)]
struct AllowExit(AtomicBool);
#[derive(Default)]
struct Documents(Mutex<workspace::Workspace>);

#[tauri::command]
fn application_test_mode(mode: tauri::State<'_, SmokeMode>) -> bool {
    mode.0
}

fn dispatch_quit(app: &tauri::AppHandle, label: &str) {
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.eval("window.dispatchEvent(new Event('soraepub-quit-requested'))");
    }
}
#[tauri::command]
fn cancel_quit(app: tauri::AppHandle) {
    if let Ok(mut state) = app.state::<Documents>().0.lock() {
        state.quitting = None;
    }
    for w in app.webview_windows().values() {
        let _ = w.eval("document.body.inert=false");
    }
}
#[tauri::command]
fn exit_confirmed(app: tauri::AppHandle, window: WebviewWindow) -> Result<(), String> {
    if !app.state::<SmokeMode>().0 {
        geometry::save(&window.as_ref().window());
    }
    let quitting = app
        .state::<Documents>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .quitting
        .is_some();
    if quitting {
        let next = app
            .state::<Documents>()
            .0
            .lock()
            .map_err(|e| e.to_string())?
            .approve(window.label())?;
        if let Some(label) = next {
            dispatch_quit(&app, &label)
        } else {
            app.state::<AllowExit>().0.store(true, Ordering::SeqCst);
            app.exit(0)
        }
    } else {
        if let Some(w) = app.get_webview_window(&format!("preview-{}", window.label())) {
            let _ = w.destroy();
        }
        window.destroy().map_err(|e| e.to_string())?;
    }
    Ok(())
}
fn main() {
    eprintln!("SoraEPUB desktop starting {}", env!("CARGO_PKG_VERSION"));
    let smoke = std::env::args().any(|a| a == "--smoke-test");
    let recovery_test = std::env::args().any(|a| a == "--recovery-test");
    tauri::Builder::default()
        .manage(SmokeMode(smoke || recovery_test))
        .manage(Documents::default())
        .manage(recovery_commands::RecoveryState::default())
        .manage(AllowExit::default())
        .setup(|app| {
            menu::install_menu(app.handle())?;

            Ok(())
        })
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            application_test_mode,
            fonts::font_families,
            recovery_commands::recovery_init,
            recovery_commands::recovery_begin,
            recovery_commands::recovery_save,
            recovery_commands::recovery_saved,
            recovery_commands::recovery_finish,
            recovery_commands::recovery_prompt,
            recovery_commands::recovery_restore,
            project_commands::preview,
            project_commands::colophon_preview,
            project_commands::export,
            project_commands::export_file,
            project_commands::book_css,
            project_commands::save_file,
            project_commands::open_file,
            image_commands::image_folder,
            image_commands::list_project_images,
            image_commands::current_image_folder,
            image_commands::image_warnings,
            image_commands::read_image,
            image_commands::read_project_image,
            project_commands::confirm_discard,
            project_commands::confirm_replace,
            exit_confirmed,
            cancel_quit,
            project_commands::new_document,
            project_commands::document_title,
            project_commands::accept_project,
            project_commands::reset_save_path,
            project_commands::confirm_replace_all,
            preview_commands::publish_preview,
            preview_commands::open_preview,
            preview_commands::open_external,
            preview_commands::preview_snapshot,
            preview_commands::preview_action,
            preview_commands::preview_source,
            preview_commands::preview_ready,
            smoke::smoke_workspace,
            smoke::smoke_report
        ])
        .on_menu_event(menu::handle_event)
        .on_window_event(|window, event| {
            if matches!(
                event,
                tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_)
            ) && !window.app_handle().state::<SmokeMode>().0
            {
                geometry::schedule(window);
            }
            if matches!(event, tauri::WindowEvent::CloseRequested { .. })
                && !window.app_handle().state::<SmokeMode>().0
            {
                geometry::save(window);
            }
            if matches!(event, tauri::WindowEvent::Destroyed) {
                if let Ok(mut state) = window.app_handle().state::<Documents>().0.lock() {
                    state.documents.remove(window.label());
                }
            }
        })
        .on_page_load(move |window, payload| {
            if window.label() == "main"
                && matches!(payload.event(), tauri::webview::PageLoadEvent::Finished)
                && (!smoke || std::env::var_os("SORAEPUB_TEST_GEOMETRY").is_some())
            {
                geometry::restore(window.app_handle());
            }
            eprintln!("SoraEPUB page {:?}: {}", payload.event(), payload.url());
            smoke::on_page_load(window, payload, smoke, recovery_test);
        })
        .build(tauri::generate_context!())
        .expect("SoraEPUBを起動できませんでした")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { api, .. } = event {
                if !app.state::<AllowExit>().0.load(Ordering::SeqCst) {
                    let labels: Vec<String> = if let Ok(state) = app.state::<Documents>().0.lock() {
                        state
                            .documents
                            .keys()
                            .filter(|label| {
                                !label.starts_with("preview-")
                                    && app.get_webview_window(label).is_some()
                            })
                            .cloned()
                            .collect()
                    } else {
                        Vec::new()
                    };
                    if labels.is_empty() {
                        return;
                    }
                    api.prevent_exit();
                    let first = if let Ok(mut state) = app.state::<Documents>().0.lock() {
                        if state.quitting.is_some() {
                            None
                        } else {
                            state.quitting = Some(labels.into());
                            state.quitting.as_ref().and_then(|q| q.front().cloned())
                        }
                    } else {
                        None
                    };
                    if let Some(label) = first {
                        dispatch_quit(app, &label)
                    }
                }
            }
        });
}
