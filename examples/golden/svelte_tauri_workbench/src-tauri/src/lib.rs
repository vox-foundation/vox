use serde::{Deserialize, Serialize};
pub fn as_string<T: serde::Serialize>(v: &T) -> String {
    let val = serde_json::to_value(v).expect("vox codegen: serde_json::to_value failed");
    if let Some(s) = val.as_str() {
        return s.to_string();
    }
    if val.is_f64() {
        if let Some(f) = val.as_f64() {
            if f.is_finite() && f.fract() == 0.0 {
                return format!("{}", f as i64);
            }
        }
    }
    val.to_string()
}
fn _storage_ready() -> bool {
    return true;
}
pub fn list_tasks(filter: String) -> Vec<String> {
    let _ready = _storage_ready();
    return vec![
        "Audit VUV v2 contrast".to_string(),
        "Verify Tauri Channel stream".to_string(),
    ];
}
pub fn create_task(title: String) -> Result<String, String> {
    return Ok(title);
}
pub fn watch_events(channel_name: String) -> Vec<String> {
    return vec!["stream:connected".to_string()];
}
