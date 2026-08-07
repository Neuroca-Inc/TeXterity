use std::collections::VecDeque;

use serde::Serialize;
use tutor_renderer_ratex::RenderVersionManifest;
use tutor_storage::ProgressSummary;

use crate::{AppError, AppResult, Feedback, TutorApp};

const MAX_RECENT_ERRORS: usize = 20;
const MAX_ERROR_BYTES: usize = 2_048;

#[derive(Debug, Serialize)]
struct DiagnosticsReport<'a> {
    format_version: u32,
    app_version: &'static str,
    platform: Platform,
    content_version: u32,
    renderer: RenderVersionManifest,
    recent_errors: Vec<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    progress: Option<AggregateProgress>,
}

#[derive(Debug, Serialize)]
struct Platform {
    os: &'static str,
    architecture: &'static str,
    family: &'static str,
}

#[derive(Debug, Serialize)]
struct AggregateProgress {
    attempts: usize,
    completed_lessons: usize,
    tracked_skills: usize,
    achievements: usize,
}

impl From<ProgressSummary> for AggregateProgress {
    fn from(summary: ProgressSummary) -> Self {
        Self {
            attempts: summary.attempts,
            completed_lessons: summary.completed_lessons,
            tracked_skills: summary.tracked_skills,
            achievements: summary.achievements,
        }
    }
}

impl TutorApp {
    pub(crate) fn record_error(&mut self, message: String) {
        push_error(&mut self.recent_errors, message);
    }

    pub(crate) fn export_diagnostics(&mut self) -> AppResult<()> {
        let report = DiagnosticsReport {
            format_version: 1,
            app_version: env!("CARGO_PKG_VERSION"),
            platform: Platform {
                os: std::env::consts::OS,
                architecture: std::env::consts::ARCH,
                family: std::env::consts::FAMILY,
            },
            content_version: self.runtime.catalog().content_version(),
            renderer: RenderVersionManifest::default(),
            recent_errors: self.recent_errors.iter().map(String::as_str).collect(),
            progress: self
                .include_progress_in_diagnostics
                .then(|| self.runtime.summary().into()),
        };
        let bytes = serde_json::to_vec_pretty(&report)
            .map_err(|error| AppError::Diagnostics(error.to_string()))?;
        std::fs::write(&self.runtime.paths().default_diagnostics, bytes)
            .map_err(|error| AppError::Diagnostics(error.to_string()))?;
        self.runtime.feedback = Some(Feedback::Information(format!(
            "Diagnostics exported to {}.",
            self.runtime.paths().default_diagnostics.display()
        )));
        Ok(())
    }
}

fn push_error(history: &mut VecDeque<String>, message: String) {
    if history.len() == MAX_RECENT_ERRORS {
        history.pop_front();
    }
    history.push_back(bound_message(message));
}

fn bound_message(mut message: String) -> String {
    if message.len() <= MAX_ERROR_BYTES {
        return message;
    }
    let mut boundary = MAX_ERROR_BYTES;
    while !message.is_char_boundary(boundary) {
        boundary -= 1;
    }
    message.truncate(boundary);
    message
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_report_omits_progress_and_machine_identity_by_default() {
        let report = DiagnosticsReport {
            format_version: 1,
            app_version: "1.0.0",
            platform: Platform {
                os: "test-os",
                architecture: "test-arch",
                family: "test-family",
            },
            content_version: 1,
            renderer: RenderVersionManifest::default(),
            recent_errors: vec!["bounded error"],
            progress: None,
        };
        let json = serde_json::to_string(&report).expect("diagnostics JSON");
        assert!(!json.contains("progress"));
        assert!(!json.contains("machine"));
        assert!(!json.contains("answer"));
        assert!(json.contains("bounded error"));
    }

    #[test]
    fn recent_error_history_is_strictly_bounded() {
        let mut history = VecDeque::new();
        for index in 0..=MAX_RECENT_ERRORS {
            push_error(&mut history, index.to_string());
        }
        assert_eq!(history.len(), MAX_RECENT_ERRORS);
        assert_eq!(history.front().map(String::as_str), Some("1"));
    }
}
