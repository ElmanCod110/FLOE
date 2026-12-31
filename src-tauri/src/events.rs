use crate::event_core::{
    cpu::CpuMonitor,
    journal::EventJournal,
    model::{CpuSample, FloeEvent},
};
use std::{path::PathBuf, sync::Mutex};
use tauri::State;

pub struct AppState {
    cpu: CpuMonitor,
    journal: EventJournal,
}

impl AppState {
    pub fn new(data_file: PathBuf) -> Self {
        let journal = EventJournal::load(data_file.clone()).unwrap_or_else(|error| {
            eprintln!("FLOE could not load event history: {error}");
            EventJournal::empty(data_file)
        });

        Self {
            cpu: CpuMonitor::new(),
            journal,
        }
    }
}

#[tauri::command]
pub fn sample_cpu(state: State<'_, Mutex<AppState>>) -> Result<CpuSample, String> {
    let mut state = state.lock().map_err(|_| "System monitor is unavailable".to_string())?;
    let sample = state.cpu.sample();

    if let Some(event) = sample.event.as_ref() {
        state.journal.push(event.clone())?;
    }

    Ok(sample)
}

#[tauri::command]
pub fn list_events(state: State<'_, Mutex<AppState>>) -> Result<Vec<FloeEvent>, String> {
    let state = state.lock().map_err(|_| "Event history is unavailable".to_string())?;
    Ok(state.journal.list())
}

#[tauri::command]
pub fn clear_events(state: State<'_, Mutex<AppState>>) -> Result<(), String> {
    let mut state = state.lock().map_err(|_| "Event history is unavailable".to_string())?;
    state.journal.clear()
}
