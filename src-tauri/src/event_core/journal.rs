use super::model::FloeEvent;
use serde::{Deserialize, Serialize};
use std::{fs, path::{Path, PathBuf}};

const MAX_EVENTS: usize = 100;

#[derive(Serialize, Deserialize, Default)]
struct EventFile {
    events: Vec<FloeEvent>,
}

pub struct EventJournal {
    path: PathBuf,
    events: Vec<FloeEvent>,
}

impl EventJournal {
    pub fn load(path: PathBuf) -> Result<Self, String> {
        let events = match fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str::<EventFile>(&raw)
                .map_err(|error| format!("Event history is invalid JSON: {error}"))?
                .events,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(format!("Cannot read event history: {error}")),
        };

        Ok(Self { path, events })
    }

    pub fn list(&self) -> Vec<FloeEvent> {
        self.events.clone()
    }

    pub fn push(&mut self, event: FloeEvent) -> Result<(), String> {
        let previous = self.events.clone();
        self.events.retain(|item| item.id != event.id);
        self.events.insert(0, event);
        self.events.truncate(MAX_EVENTS);

        if let Err(error) = self.persist() {
            self.events = previous;
            return Err(error);
        }
        Ok(())
    }

    pub fn clear(&mut self) -> Result<(), String> {
        let previous = std::mem::take(&mut self.events);
        if let Err(error) = self.persist() {
            self.events = previous;
            return Err(error);
        }
        Ok(())
    }

    fn persist(&self) -> Result<(), String> {
        let parent = self.path.parent()
            .ok_or_else(|| "Event storage path is invalid".to_string())?;
        fs::create_dir_all(parent)
            .map_err(|error| format!("Cannot create event storage: {error}"))?;

        let payload = serde_json::to_string_pretty(&EventFile { events: self.events.clone() })
            .map_err(|error| format!("Cannot encode event history: {error}"))?;
        let temporary = temporary_path(&self.path);
        fs::write(&temporary, payload)
            .map_err(|error| format!("Cannot write event history: {error}"))?;
        fs::rename(&temporary, &self.path)
            .map_err(|error| format!("Cannot replace event history: {error}"))
    }

    #[cfg(test)]
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

fn temporary_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::{SystemTime, UNIX_EPOCH}};

    fn temp_path() -> PathBuf {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        std::env::temp_dir().join(format!("floe-event-journal-{nonce}/events.json"))
    }

    fn event(id: &str) -> FloeEvent {
        FloeEvent {
            id: id.into(),
            source: "test".into(),
            title: "Test event".into(),
            description: "Journal test".into(),
            severity: "info".into(),
            timestamp: 1,
        }
    }

    #[test]
    fn missing_history_starts_empty_and_persists_new_events() {
        let path = temp_path();
        let mut journal = EventJournal::load(path.clone()).unwrap();
        assert!(journal.list().is_empty());
        journal.push(event("one")).unwrap();

        let loaded = EventJournal::load(path.clone()).unwrap();
        assert_eq!(loaded.list(), vec![event("one")]);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn duplicate_ids_are_replaced_and_clear_is_persisted() {
        let path = temp_path();
        let mut journal = EventJournal::load(path.clone()).unwrap();
        let mut updated = event("same");
        updated.title = "Updated".into();
        journal.push(event("same")).unwrap();
        journal.push(updated.clone()).unwrap();
        assert_eq!(journal.list(), vec![updated]);

        journal.clear().unwrap();
        assert!(EventJournal::load(path.clone()).unwrap().list().is_empty());
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn malformed_history_is_reported_without_overwriting_the_file() {
        let path = temp_path();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{broken").unwrap();

        assert!(EventJournal::load(path.clone()).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{broken");
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
