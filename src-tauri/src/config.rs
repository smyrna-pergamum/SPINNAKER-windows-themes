// Settings are one JSON document owned by the frontend; Rust only stores it
// and tells every window when it changes.
use serde_json::Value;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};

pub fn data_dir(app: &AppHandle) -> PathBuf {
    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("spinnaker"));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn config_path(app: &AppHandle) -> PathBuf {
    data_dir(app).join("config.json")
}

#[tauri::command]
pub fn config_get(app: AppHandle) -> Value {
    std::fs::read_to_string(config_path(&app))
        .ok()
        // A file saved by hand (Notepad, PowerShell) may start with a BOM.
        .and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
        .unwrap_or(Value::Null)
}

#[tauri::command]
pub fn config_set(app: AppHandle, value: Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?;
    let path = config_path(&app);
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    let _ = app.emit("config-changed", &value);
    Ok(())
}
