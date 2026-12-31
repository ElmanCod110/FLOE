mod event_core;
mod events;

use std::{fs, sync::Mutex};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_file = app.path().app_data_dir()?.join("events.json");
            if let Some(parent) = data_file.parent() {
                fs::create_dir_all(parent)?;
            }
            app.manage(Mutex::new(events::AppState::new(data_file)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            events::sample_cpu,
            events::list_events,
            events::clear_events
        ])
        .run(tauri::generate_context!())
        .expect("error while running FLOE");
}
