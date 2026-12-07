use crate::music::Note;
use anyhow::{Context, Result};
use serde::Serialize;
use std::collections::VecDeque;
use std::fs::{File, OpenOptions, create_dir_all};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
struct LatencySample {
    milliseconds: f64,
    #[allow(dead_code)]
    note: Note,
    #[allow(dead_code)]
    action: &'static str,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct LatencySummary {
    pub count: usize,
    pub avg_ms: Option<f64>,
    pub p95_ms: Option<f64>,
    pub max_ms: Option<f64>,
    pub min_ms: Option<f64>,
    pub g0_pass_avg_100ms: bool,
}

#[derive(Debug)]
pub struct LatencyTracker {
    samples: VecDeque<LatencySample>,
}

impl LatencyTracker {
    pub fn new(window: usize) -> Self {
        Self {
            samples: VecDeque::with_capacity(window.max(1)),
        }
    }

    pub fn record(
        &mut self,
        start: Instant,
        end: Instant,
        note: Note,
        action: &'static str,
    ) -> f64 {
        let milliseconds = end.saturating_duration_since(start).as_secs_f64() * 1000.0;
        if self.samples.len() == self.samples.capacity() {
            self.samples.pop_front();
        }
        self.samples.push_back(LatencySample {
            milliseconds,
            note,
            action,
        });
        milliseconds
    }

    pub fn record_duration(&mut self, duration: Duration, note: Note, action: &'static str) {
        let now = Instant::now();
        self.record(now.checked_sub(duration).unwrap_or(now), now, note, action);
    }

    pub fn summary(&self) -> LatencySummary {
        if self.samples.is_empty() {
            return LatencySummary::default();
        }
        let mut values: Vec<f64> = self
            .samples
            .iter()
            .map(|sample| sample.milliseconds)
            .collect();
        values.sort_by(f64::total_cmp);
        let sum: f64 = values.iter().sum();
        let average = sum / values.len() as f64;
        let round = |value: f64| (value * 100.0).round() / 100.0;
        LatencySummary {
            count: values.len(),
            avg_ms: Some(round(average)),
            p95_ms: Some(round(
                values[((values.len() - 1) as f64 * 0.95).round() as usize],
            )),
            max_ms: Some(round(*values.last().unwrap())),
            min_ms: Some(round(values[0])),
            g0_pass_avg_100ms: average <= 100.0,
        }
    }
}

#[derive(Debug)]
pub struct EventLogger {
    file: Mutex<Option<File>>,
}

impl EventLogger {
    pub fn new(path: impl AsRef<Path>, enabled: bool) -> Result<Self> {
        let file = if enabled {
            let path = path.as_ref();
            if let Some(parent) = path.parent() {
                create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
            }
            Some(OpenOptions::new().create(true).append(true).open(path)?)
        } else {
            None
        };
        Ok(Self {
            file: Mutex::new(file),
        })
    }

    pub fn log<T: Serialize>(&self, event_type: &str, payload: &T) {
        let Ok(mut guard) = self.file.lock() else {
            return;
        };
        let Some(file) = guard.as_mut() else {
            return;
        };
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f64();
        let row = serde_json::json!({ "ts": timestamp, "type": event_type, "payload": payload });
        if let Err(error) = writeln!(file, "{row}").and_then(|_| file.flush()) {
            log::warn!("failed to write telemetry: {error}");
        }
    }

    pub fn event(&self, event_type: &str) {
        self.log(event_type, &serde_json::Value::Null);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_summary_does_not_pass_g0() {
        assert!(!LatencyTracker::new(10).summary().g0_pass_avg_100ms);
    }

    #[test]
    fn calculates_summary_and_respects_g0() {
        let mut tracker = LatencyTracker::new(10);
        for _ in 0..10 {
            tracker.record_duration(Duration::from_millis(80), Note::new(28), "test");
        }
        let summary = tracker.summary();
        assert_eq!(summary.count, 10);
        assert_eq!(summary.avg_ms, Some(80.0));
        assert!(summary.g0_pass_avg_100ms);
    }

    #[test]
    fn retains_only_the_configured_window() {
        let mut tracker = LatencyTracker::new(2);
        for ms in [10, 20, 200] {
            tracker.record_duration(Duration::from_millis(ms), Note::new(28), "test");
        }
        let summary = tracker.summary();
        assert_eq!(summary.count, 2);
        assert_eq!(summary.min_ms, Some(20.0));
        assert!(!summary.g0_pass_avg_100ms);
    }
}
