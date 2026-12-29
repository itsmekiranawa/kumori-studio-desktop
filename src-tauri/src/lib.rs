#[tauri::command]
fn win_start_drag(window: tauri::Window) -> Result<(), String> {
    window.start_dragging().map_err(|e| e.to_string())
}

#[tauri::command]
fn win_minimize(window: tauri::Window) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
fn win_is_maximized(window: tauri::Window) -> Result<bool, String> {
    window.is_maximized().map_err(|e| e.to_string())
}

#[tauri::command]
fn win_toggle_maximize(window: tauri::Window) -> Result<bool, String> {
    if window.is_maximized().map_err(|e| e.to_string())? {
        window.unmaximize().map_err(|e| e.to_string())?;
        Ok(false)
    } else {
        window.maximize().map_err(|e| e.to_string())?;
        Ok(true)
    }
}

#[tauri::command]
fn win_close(window: tauri::Window) -> Result<(), String> {
    window.close().map_err(|e| e.to_string())
}

#[tauri::command]
fn save_mp4_dialog(request: tauri::ipc::Request<'_>) -> Result<Option<String>, String> {
    let default_name = request
        .headers()
        .get("x-file-name")
        .and_then(|v| v.to_str().ok())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Kumori_Studio_Export.mp4");

    let bytes = match request.body() {
        tauri::ipc::InvokeBody::Raw(data) => data,
        _ => return Err("Payload MP4 tidak valid (harus berupa raw bytes)".to_string()),
    };

    let picked = rfd::FileDialog::new()
        .set_title("Simpan Video MP4 — Kumori Studio Desktop")
        .set_file_name(default_name)
        .add_filter("MP4 Video", &["mp4"])
        .save_file();

    if let Some(mut path) = picked {
        if path.extension().is_none() {
            path.set_extension("mp4");
        }
        std::fs::write(&path, bytes).map_err(|e| format!("Gagal menyimpan file MP4: {e}"))?;
        Ok(Some(path.to_string_lossy().to_string()))
    } else {
        Ok(None)
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            win_start_drag,
            win_minimize,
            win_is_maximized,
            win_toggle_maximize,
            win_close,
            save_mp4_dialog
        ])
        .run(tauri::generate_context!())
        .expect("error while running Kumori Studio Desktop");
}
