//! コピーした試験専用ソースにだけ組み込む。UI/JSを実行しない独立時計。
use std::sync::Once;
static START: Once = Once::new();
pub(crate) fn start() {
    if std::env::var("SORAEPUB_PERFORMANCE_PULSE").as_deref() != Ok("1") { return; }
    START.call_once(|| { std::thread::spawn(|| {
        let start=std::time::Instant::now();
        loop {
            println!("SORAEPUB_NATIVE_PULSE {}",serde_json::json!({"native_seconds":start.elapsed().as_secs_f64(),"pid":std::process::id()}));
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
    }); });
}
