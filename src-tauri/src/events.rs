use crate::event_core::{
    engine::{EventEngine, EventSnapshot},
    model::FloeEvent,
};
use std::sync::{Arc, Mutex};
use tauri::State;

#[tauri::command]
pub fn get_snapshot(
    state: State<'_, Arc<Mutex<EventEngine>>>,
) -> Result<EventSnapshot, String> {
    let mut engine = state.lock().map_err(|_| "Event engine is unavailable".to_string())?;
    Ok(engine.snapshot())
}

#[tauri::command]
pub fn acknowledge_events(
    state: State<'_, Arc<Mutex<EventEngine>>>,
    event_ids: Vec<String>,
) -> Result<(), String> {
    let mut engine = state.lock().map_err(|_| "Event engine is unavailable".to_string())?;
    engine.acknowledge_events(&event_ids);
    Ok(())
}

#[tauri::command]
pub fn acknowledge_errors(
    state: State<'_, Arc<Mutex<EventEngine>>>,
    errors: Vec<String>,
) -> Result<(), String> {
    let mut engine = state.lock().map_err(|_| "Event engine is unavailable".to_string())?;
    engine.acknowledge_errors(&errors);
    Ok(())
}

#[tauri::command]
pub fn list_events(
    state: State<'_, Arc<Mutex<EventEngine>>>,
) -> Result<Vec<FloeEvent>, String> {
    let engine = state.lock().map_err(|_| "Event history is unavailable".to_string())?;
    Ok(engine.list_events())
}

#[tauri::command]
pub fn clear_events(
    state: State<'_, Arc<Mutex<EventEngine>>>,
) -> Result<(), String> {
    let mut engine = state.lock().map_err(|_| "Event history is unavailable".to_string())?;
    engine.clear_events()
}
