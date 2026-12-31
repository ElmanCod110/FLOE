use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use sysinfo::System;
use tauri::State;

const CPU_ALERT_THRESHOLD: f32 = 85.0;
const CPU_RECOVERY_THRESHOLD: f32 = 75.0;
const CPU_SUSTAINED_FOR: Duration = Duration::from_secs(10);
const CPU_ALERT_COOLDOWN: Duration = Duration::from_secs(60);
const MAX_EVENTS: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FloeEvent {
    pub id: String,
    pub source: String,
    pub title: String,
    pub description: String,
    pub severity: String,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuSample {
    pub usage: f32,
    pub event: Option<FloeEvent>,
}

#[derive(Serialize, Deserialize, Default)]
struct EventFile {
    events: Vec<FloeEvent>,
}

pub struct AppState {
    system: System,
    events: Vec<FloeEvent>,
    data_file: PathBuf,
    high_cpu_since: Option<Instant>,
    last_cpu_alert: Option<Instant>,
    cpu_alert_active: bool,
}

impl AppState {
    pub fn new(data_file: PathBuf) -> Self {
        let events = fs::read_to_string(&data_file)
            .ok()
            .and_then(|raw| serde_json::from_str::<EventFile>(&raw).ok())
            .map(|file| file.events)
            .unwrap_or_default();

        let mut system = System::new();
        system.refresh_cpu();

        Self {
            system,
            events,
            data_file,
            high_cpu_since: None,
            last_cpu_alert: None,
            cpu_alert_active: false,
        }
    }

    fn persist(&self) -> Result<(), String> {
        let parent = self.data_file.parent()
            .ok_or_else(|| "Event storage path is invalid".to_string())?;
        fs::create_dir_all(parent).map_err(|error| format!("Cannot create event storage: {error}"))?;
        let payload = serde_json::to_string_pretty(&EventFile { events: self.events.clone() })
            .map_err(|error| format!("Cannot encode event history: {error}"))?;
        fs::write(&self.data_file, payload)
            .map_err(|error| format!("Cannot save event history: {error}"))
    }
}

#[tauri::command]
pub fn sample_cpu(state: State<'_, Mutex<AppState>>) -> Result<CpuSample, String> {
    let mut state = state.lock().map_err(|_| "System monitor is unavailable".to_string())?;
    state.system.refresh_cpu();
    let usage = state.system.global_cpu_info().cpu_usage().clamp(0.0, 100.0);
    let now = Instant::now();
    let mut event = None;

    if usage >= CPU_ALERT_THRESHOLD {
        let started = *state.high_cpu_since.get_or_insert(now);
        let sustained = now.duration_since(started) >= CPU_SUSTAINED_FOR;
        let cooldown_elapsed = state.last_cpu_alert
            .map(|last| now.duration_since(last) >= CPU_ALERT_COOLDOWN)
            .unwrap_or(true);

        if sustained && cooldown_elapsed {
            let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)
                .unwrap_or_default().as_secs();
            let created = FloeEvent {
                id: format!("cpu-{timestamp}"),
                source: "system.cpu".to_string(),
                title: "Sustained CPU activity".to_string(),
                description: format!("Processor usage remained above {CPU_ALERT_THRESHOLD:.0}% for at least 10 seconds (currently {usage:.0}%)."),
                severity: "warning".to_string(),
                timestamp,
            };
            state.events.insert(0, created.clone());
            state.events.truncate(MAX_EVENTS);
            state.last_cpu_alert = Some(now);
            state.cpu_alert_active = true;
            state.persist()?;
            event = Some(created);
        }
    } else if usage < CPU_RECOVERY_THRESHOLD {
        state.high_cpu_since = None;
        state.cpu_alert_active = false;
    }

    Ok(CpuSample { usage, event })
}

#[tauri::command]
pub fn list_events(state: State<'_, Mutex<AppState>>) -> Result<Vec<FloeEvent>, String> {
    let state = state.lock().map_err(|_| "Event history is unavailable".to_string())?;
    Ok(state.events.clone())
}

#[tauri::command]
pub fn clear_events(state: State<'_, Mutex<AppState>>) -> Result<(), String> {
    let mut state = state.lock().map_err(|_| "Event history is unavailable".to_string())?;
    state.events.clear();
    state.persist()
}
