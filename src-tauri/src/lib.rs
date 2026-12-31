mod event_core;
mod events;
mod media;

use event_core::{cpu::CpuMonitor, engine::EventEngine};
use std::{
    fs,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use tauri::Manager;

const EVENT_POLL_INTERVAL: Duration = Duration::from_millis(2500);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_file = app.path().app_data_dir()?.join("events.json");
            if let Some(parent) = data_file.parent() {
                fs::create_dir_all(parent)?;
            }

            let engine = Arc::new(Mutex::new(EventEngine::new(
                data_file,
                vec![Box::new(CpuMonitor::new())],
            )));
            app.manage(Arc::clone(&engine));

            let background_engine = Arc::clone(&engine);
            thread::Builder::new()
                .name("floe-event-engine".into())
                .spawn(move || loop {
                    thread::sleep(EVENT_POLL_INTERVAL);
                    match background_engine.lock() {
                        Ok(mut engine) => engine.poll(),
                        Err(_) => break,
                    }
                })?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            events::get_snapshot,
            events::acknowledge_events,
            events::acknowledge_errors,
            events::list_events,
            events::clear_events,
            media::get_media_snapshot,
            media::get_media_artwork,
            media::control_media
        ])
        .run(tauri::generate_context!())
        .expect("error while running FLOE");
}
