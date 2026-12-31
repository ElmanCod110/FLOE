use super::model::FloeEvent;

#[derive(Default)]
pub struct SourceOutput {
    pub cpu_usage: Option<f32>,
    pub events: Vec<FloeEvent>,
}

pub trait EventSource: Send {
    fn collect(&mut self) -> Result<SourceOutput, String>;
}
