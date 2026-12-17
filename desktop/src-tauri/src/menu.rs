//! ネイティブメニューの定義と、対象書類への操作配送。
use tauri::Manager;

pub(crate) fn install_menu(app: &tauri::AppHandle) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem as P, Submenu};
    let item =
        |id: &str, title: &str, key: Option<&str>| MenuItem::with_id(app, id, title, true, key);
    let file = Submenu::with_items(
        app,
        "ファイル",
        true,
        &[
            &item("new", "新規", Some("CmdOrCtrl+N"))?,
            &item("open", "制作データを開く…", Some("CmdOrCtrl+O"))?,
            &item("import", "本文を読み込む…", None)?,
            &P::separator(app)?,
            &item("save", "保存", Some("CmdOrCtrl+S"))?,
            &item("save-as", "別名で保存…", Some("CmdOrCtrl+Shift+S"))?,
            &item("recover", "作業バックアップから復旧…", None)?,
            &item("export", "EPUBを書き出す…", Some("CmdOrCtrl+Shift+E"))?,
            &item("export-text", "本文テキストを書き出す…", None)?,
            &P::separator(app)?,
            &item("close", "ウィンドウを閉じる", Some("CmdOrCtrl+W"))?,
        ],
    )?;
    let redo_key = if cfg!(target_os = "windows") {
        "Ctrl+Y"
    } else {
        "CmdOrCtrl+Shift+Z"
    };
    let edit = Submenu::with_items(
        app,
        "編集",
        true,
        &[
            &item("undo", "元に戻す", Some("CmdOrCtrl+Z"))?,
            &item("redo", "やり直す", Some(redo_key))?,
            &P::separator(app)?,
            &P::cut(app, Some("カット"))?,
            &P::copy(app, Some("コピー"))?,
            &P::paste(app, Some("ペースト"))?,
            &P::select_all(app, Some("すべてを選択"))?,
            &P::separator(app)?,
            &item("find", "検索・置換…", Some("CmdOrCtrl+F"))?,
        ],
    )?;
    // 同じパレット定義からメニューを作り、項目と入力条件を一致させる。
    let annotations = Submenu::new(app, "注記", true)?;
    let palette: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../app/src/palette.json")).expect("同梱注記パレット");
    let mut current: Option<Submenu<tauri::Wry>> = None;
    let mut category = "";
    for (index, annotation) in palette.iter().enumerate() {
        let name = annotation["category"].as_str().expect("注記分類");
        if category != name {
            let group = Submenu::new(app, name, true)?;
            annotations.append(&group)?;
            current = Some(group);
            category = name;
        }
        current.as_ref().unwrap().append(&item(
            &format!("note:{index}"),
            annotation["label"].as_str().expect("注記名"),
            None,
        )?)?;
    }
    let view = Submenu::with_items(
        app,
        "表示",
        true,
        &[
            &item("sidebar", "サイドバーを切り替える", None)?,
            &item("metadata", "書誌情報…", None)?,
            &item("appearance", "エディタの表示設定…", None)?,
        ],
    )?;
    let windows = Submenu::with_items(
        app,
        "ウィンドウ",
        true,
        &[
            &item("minimize", "最小化", None)?,
            &item("maximize", "最大化／元に戻す", None)?,
        ],
    )?;
    #[cfg(target_os = "macos")]
    let application = Submenu::with_items(
        app,
        "SoraEPUB",
        true,
        &[
            &P::about(app, Some("SoraEPUBについて"), None)?,
            &P::separator(app)?,
            &P::hide(app, Some("SoraEPUBを隠す"))?,
            &item("quit", "SoraEPUBを終了", Some("CmdOrCtrl+Q"))?,
        ],
    )?;
    #[cfg(target_os = "macos")]
    app.set_menu(Menu::with_items(
        app,
        &[&application, &file, &edit, &annotations, &view, &windows],
    )?)?;
    #[cfg(not(target_os = "macos"))]
    {
        file.append(&P::separator(app)?)?;
        file.append(&item("quit", "終了", Some("Ctrl+Q"))?)?;
        let help = Submenu::with_items(
            app,
            "ヘルプ",
            true,
            &[&P::about(app, Some("SoraEPUBについて"), None)?],
        )?;
        app.set_menu(Menu::with_items(
            app,
            &[&file, &edit, &annotations, &view, &windows, &help],
        )?)?;
    }
    Ok(())
}

pub(crate) fn handle_event(app: &tauri::AppHandle, event: tauri::menu::MenuEvent) {
    let action = event.id().as_ref();

    // macOSの定義済みQuitはterminate:を直接呼ぶ。Tauriの終了要求を
    // 経由させ、全書類の未保存確認と「戻る」を有効にする。
    if action == "quit" {
        app.exit(0);
        return;
    }

    if let Some(focused) = app
        .webview_windows()
        .values()
        .find(|w| w.is_focused().unwrap_or(false))
    {
        match action {
            "close" => {
                let _ = focused.close();
                return;
            }
            "minimize" => {
                let _ = focused.minimize();
                return;
            }
            "maximize" => {
                let _ = focused.is_maximized().and_then(|max| {
                    if max {
                        focused.unmaximize()
                    } else {
                        focused.maximize()
                    }
                });
                return;
            }
            _ => {}
        }
        let w = if let Some(owner) = focused.label().strip_prefix("preview-") {
            app.get_webview_window(owner)
                .unwrap_or_else(|| focused.clone())
        } else {
            focused.clone()
        };
        if let Ok(json) = serde_json::to_string(action) {
            let _=w.eval(format!("if(!document.body.inert)window.dispatchEvent(new CustomEvent('soraepub-menu',{{detail:{json}}}))"));
        }
    }
}
