use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FloeEvent {
    pub id: String,
    pub source: String,
    pub title: String,
    pub description: String,
    pub severity: String,
    pub timestamp: u64,
}
