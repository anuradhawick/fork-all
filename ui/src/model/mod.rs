//! Application state and operations shared by the views.
mod controls;
mod execution;
mod preferences;
mod timeline;

pub(crate) use controls::Controls;
use preferences::Preferences;
pub(crate) use timeline::TimelineState;

use fork_all_core::{
    capture::Capture,
    model::Recording,
    preparation::Preparation,
};
use std::path::Path;

pub(crate) struct Model {
    pub(crate) recording: Option<Recording>,
    pub(crate) controls: Controls,
    pub(crate) ui: UiState,
    pub(crate) preferences: Preferences,
    pub(crate) status: String,
    pub(crate) output: String,
    capture: Option<Capture>,
    preparation: Option<(Preparation, Vec<String>)>,
}

#[derive(Default)]
pub(crate) struct UiState {
    pub(crate) selected: Option<u64>,
    pub(crate) timeline: TimelineState,
    pub(crate) show_files: bool,
    pub(crate) show_output: bool,
}

impl Model {
    pub(crate) fn new() -> Self {
        let controls = Controls::default();
        Self {
            recording: None,
            controls,
            ui: UiState::default(),
            preferences: Preferences::default(),
            status: "Record a command or load an example to begin".into(),
            output: String::new(),
            capture: None,
            preparation: None,
        }
    }

    pub(crate) fn is_busy(&self) -> bool {
        self.capture.is_some() || self.preparation.is_some()
    }

    pub(crate) fn clear_all(&mut self) {
        if self.is_busy() {
            return;
        }
        self.controls.clear_execution();
        self.recording = None;
        self.ui.timeline = TimelineState::default();
        self.ui.selected = None;
        self.output.clear();
        self.ui.show_files = false;
        self.status = "Record a command or load an example to begin".into();
    }

    pub(crate) fn load_example(&mut self) {
        if self.is_busy() {
            return;
        }
        self.controls.load_example();
        let mut demo_recording = Recording::demo();
        demo_recording.execution = self.controls.execution.clone();
        self.recording = Some(demo_recording);
        self.ui.selected = Some(2);
        self.output.clear();
        self.ui.show_files = false;
        self.ui.timeline = TimelineState::default();
        self.ui.timeline.fit(
            self.recording
                .as_ref()
                .expect("Recording not inited")
                .duration_ns,
        );

        self.status = "Synthetic example · no command has been executed".into();
    }

    pub(crate) fn open_recording(&mut self, path: &Path) {
        if self.is_busy() {
            return;
        }
        match Recording::load(path) {
            Ok(r) => {
                self.controls.execution = r.execution.clone();
                self.controls.env_var_input.clear();
                self.controls.before_command_input.clear();
                self.recording = Some(r);
                self.controls.file_path = path.display().to_string();
                self.ui.selected = None;
                self.ui.timeline.clear_filter();
                self.output.clear();
                self.ui.timeline.fit(
                    self.recording
                        .as_ref()
                        .expect("Recording not inited")
                        .duration_ns,
                );
                self.status = format!("Opened {}", path.display());
            }
            Err(e) => self.status = format!("Open failed: {e}"),
        }
    }

    pub(crate) fn save_recording(&mut self, path: &Path) {
        if self.is_busy() {
            return;
        }
        self.status = if let Some(recording) = self.recording.as_ref() {
            match recording.save(path) {
                Ok(()) => {
                    self.controls.file_path = path.display().to_string();
                    format!("Saved {}", path.display())
                }
                Err(e) => format!("Save failed: {e}"),
            }
        } else {
            "Recording not inited".to_string()
        }
    }
}
