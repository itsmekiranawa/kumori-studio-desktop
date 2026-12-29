use tauri_plugin_dialog::DialogExt;

#[tauri::command]
fn win_start_drag(window: tauri::Window) {
  let _ = window.start_dragging();
}

#[tauri::command]
fn win_minimize(window: tauri::Window) {
  let _ = window.minimize();
}

#[tauri::command]
fn win_toggle_maximize(window: tauri::Window) {
  if window.is_maximized().unwrap_or(false) {
    let _ = window.unmaximize();
  } else {
    let _ = window.maximize();
  }
}

#[tauri::command]
fn win_close(window: tauri::Window) {
  let _ = window.close();
}

#[tauri::command]
async fn save_mp4_dialog(
  app: tauri::AppHandle,
  request: tauri::ipc::Request<'_>,
) -> Result<Option<String>, String> {
  let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
    return Err("Data video tidak valid".into());
  };

  let default_name = request
    .headers()
    .get("x-file-name")
    .and_then(|v| v.to_str().ok())
    .unwrap_or("kumori_visualizer.mp4");

  let file_path = app
    .dialog()
    .file()
    .set_title("Simpan Video MP4")
    .set_file_name(default_name)
    .add_filter("Video MP4", &["mp4"])
    .blocking_save_file();

  if let Some(fp) = file_path {
    if let Some(path) = fp.as_path() {
      std::fs::write(path, bytes).map_err(|e| format!("Gagal menyimpan file: {e}"))?;
      return Ok(Some(path.display().to_string()));
    }
  }

  Ok(None)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .plugin(tauri_plugin_dialog::init())
    .setup(|app| {
      if cfg!(debug_assertions) {
        app.handle().plugin(
          tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .build(),
        )?;
      }
      Ok(())
    })
    .invoke_handler(tauri::generate_handler![
      save_mp4_dialog,
      win_start_drag,
      win_minimize,
      win_toggle_maximize,
      win_close
    ])
    .run(tauri::generate_context!())
    .expect("error while building tauri application");
}