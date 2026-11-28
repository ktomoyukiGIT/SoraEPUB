use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering as ReadyOrdering};
use tauri::Manager;
static RESTORED: AtomicBool = AtomicBool::new(false);
#[derive(Serialize, Deserialize)]
struct Geometry {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}
fn directory(app: &tauri::AppHandle) -> tauri::Result<std::path::PathBuf> {
    if app.state::<crate::SmokeMode>().0 {
        if let Some(path) = std::env::var_os("SORAEPUB_TEST_GEOMETRY") {
            return Ok(path.into());
        }
    }
    app.path().app_config_dir()
}
fn visible(g: &Geometry, x: i32, y: i32, width: u32, height: u32) -> bool {
    g.x as i64 + g.width as i64 > x as i64 + 80
        && g.y >= y
        && (g.x as i64) < x as i64 + width as i64 - 80
        && (g.y as i64) < y as i64 + height as i64 - 80
}
pub fn save(window: &tauri::Window) {
    if !RESTORED.load(ReadyOrdering::Relaxed)
        || window.label() != "main"
        || window.is_maximized().unwrap_or(false)
        || window.is_fullscreen().unwrap_or(false)
    {
        return;
    }
    if let (Ok(p), Ok(s), Ok(dir)) = (
        window.outer_position(),
        window.inner_size(),
        directory(window.app_handle()),
    ) {
        let g = Geometry {
            x: p.x,
            y: p.y,
            width: s.width,
            height: s.height,
        };
        if let Ok(data) = serde_json::to_vec(&g) {
            let _ = std::fs::create_dir_all(&dir);
            let _ = crate::files::atomic_write(&dir.join("window.json"), &data);
        }
    }
}
pub fn restore(app: &tauri::AppHandle) {
    RESTORED.store(true, ReadyOrdering::Relaxed);
    let Some(w) = app.get_webview_window("main") else {
        return;
    };
    let Ok(dir) = directory(app) else {
        return;
    };
    let Ok(data) = std::fs::read(dir.join("window.json")) else {
        return;
    };
    let Ok(g) = serde_json::from_slice::<Geometry>(&data) else {
        return;
    };
    if !(600..=10000).contains(&g.width) || !(400..=10000).contains(&g.height) {
        return;
    }
    let _ = w.set_size(tauri::PhysicalSize::new(g.width, g.height));
    if let Ok(monitors) = w.available_monitors() {
        if monitors.iter().any(|m| {
            let p = m.position();
            let s = m.size();
            visible(&g, p.x, p.y, s.width, s.height)
        }) {
            let _ = w.set_position(tauri::PhysicalPosition::new(g.x, g.y));
        } else {
            let _ = w.center();
        }
    }
}
pub fn schedule(window: &tauri::Window) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    if !RESTORED.load(ReadyOrdering::Relaxed) || window.label() != "main" {
        return;
    }
    let n = NEXT.fetch_add(1, Ordering::Relaxed) + 1;
    let w = window.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(400));
        if NEXT.load(Ordering::Relaxed) == n {
            save(&w)
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn title_bar_must_be_visible_on_any_monitor() {
        let g = Geometry {
            x: 10,
            y: -800,
            width: 1200,
            height: 900,
        };
        assert!(!visible(&g, 0, 0, 1920, 1080));
        let g = Geometry {
            x: -1400,
            y: 20,
            width: 1200,
            height: 800,
        };
        assert!(visible(&g, -1920, 0, 1920, 1080));
        assert!(!visible(&g, 0, 0, 1920, 1080));
    }
    #[test]
    fn geometry_roundtrip_keeps_negative_monitor_coordinates() {
        let g = Geometry {
            x: -1400,
            y: 20,
            width: 1200,
            height: 800,
        };
        let restored: Geometry = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
        assert_eq!(
            (restored.x, restored.y, restored.width, restored.height),
            (-1400, 20, 1200, 800)
        );
    }
}
