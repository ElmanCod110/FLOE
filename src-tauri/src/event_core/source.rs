use super::model::FloeEvent;

#[derive(Debug, Clone)]
pub struct MetricSample {
    pub key: String,
    pub value: f32,
}

#[derive(Default)]
pub struct SourceOutput {
    pub metrics: Vec<MetricSample>,
    pub events: Vec<FloeEvent>,
}

pub trait EventSource: Send {
    fn collect(&mut self) -> Result<SourceOutput, String>;
}
