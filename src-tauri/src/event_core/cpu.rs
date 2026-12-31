use super::{
    model::FloeEvent,
    source::{EventSource, MetricSample, SourceOutput},
};
use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use sysinfo::System;

const CPU_ALERT_THRESHOLD: f32 = 85.0;
const CPU_SUSTAINED_FOR: Duration = Duration::from_secs(10);
const CPU_ALERT_COOLDOWN: Duration = Duration::from_secs(60);
static EVENT_SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub struct CpuMonitor {
    system: System,
    high_cpu_since: Option<Instant>,
    last_cpu_alert: Option<Instant>,
}

impl CpuMonitor {
    pub fn new() -> Self {
        let mut system = System::new();
        system.refresh_cpu();
        Self { system, high_cpu_since: None, last_cpu_alert: None }
    }

    fn sample(&mut self) -> SourceOutput {
        self.system.refresh_cpu();
        let usage = self.system.global_cpu_info().cpu_usage().clamp(0.0, 100.0);
        let now = Instant::now();
        let mut events = Vec::new();

        if usage >= CPU_ALERT_THRESHOLD {
            let started = *self.high_cpu_since.get_or_insert(now);
            let sustained = now.duration_since(started) >= CPU_SUSTAINED_FOR;
            let cooldown_elapsed = self.last_cpu_alert
                .map(|last| now.duration_since(last) >= CPU_ALERT_COOLDOWN)
                .unwrap_or(true);

            if sustained && cooldown_elapsed {
                let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)
                    .unwrap_or_default().as_secs();
                let sequence = EVENT_SEQUENCE.fetch_add(1, Ordering::Relaxed);
                events.push(FloeEvent {
                    id: format!("cpu-{timestamp}-{sequence}"),
                    source: "system.cpu".into(),
                    title: "Sustained CPU activity".into(),
                    description: format!(
                        "Processor usage remained above {CPU_ALERT_THRESHOLD:.0}% for at least 10 seconds (currently {usage:.0}%)."
                    ),
                    severity: "warning".into(),
                    timestamp,
                });
                self.last_cpu_alert = Some(now);
                self.high_cpu_since = None;
            }
        } else {
            self.high_cpu_since = None;
        }

        SourceOutput { metrics: vec![MetricSample { key: "system.cpu.usage".into(), value: usage }], events }
    }
}

impl EventSource for CpuMonitor {
    fn collect(&mut self) -> Result<SourceOutput, String> {
        Ok(self.sample())
    }
}
