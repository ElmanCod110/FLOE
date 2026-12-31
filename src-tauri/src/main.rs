#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Mutex;
use sysinfo::System;
use tauri::State;

struct Telemetry(Mutex<System>);

#[tauri::command]
fn sample_cpu(state: State<'_, Telemetry>) -> Result<f32, String> {
    let mut system = state.0.lock().map_err(|_| "CPU sampler is unavailable".to_string())?;
    system.refresh_cpu();
    Ok(system.global_cpu_info().cpu_usage().clamp(0.0, 100.0))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut system = System::new();
    system.refresh_cpu();

    tauri::Builder::default()
        .manage(Telemetry(Mutex::new(system)))
        .invoke_handler(tauri::generate_handler![sample_cpu])
        .run(tauri::generate_context!())
        .expect("error while running FLOE");
}

fn main() {
    run();
}