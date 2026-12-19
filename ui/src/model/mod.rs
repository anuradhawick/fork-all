//! Application state and operations shared by the views.
mod controls;
mod execution;
mod timeline;

pub(crate) use controls::Controls;
pub(crate) use timeline::TimelineState;

use eframe::egui;
use fork_all_core::{capture::Capture, model::Recording, preparation::Preparation};
use std::path::Path;

pub(crate) struct Model {
    pub(crate) recording: Recording,
    pub(crate) controls: Controls,
    pub(crate) ui: UiState,
    pub(crate) status: String,
    pub(crate) output: String,
    capture: Option<Capture>,
    preparation: Option<(Preparation, Vec<String>)>,
}

pub(crate) struct UiState {
    pub(crate) selected: Option<u64>,
    pub(crate) timeline: TimelineState,
    pub(crate) show_files: bool,
    pub(crate) show_output: bool,
    pub(crate) theme: egui::ThemePreference,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            selected: None,
            timeline: TimelineState::default(),
            show_files: false,
            show_output: false,
            theme: egui::ThemePreference::Dark,
        }
    }
}

impl Model {
    pub(crate) fn new() -> Self {
        let controls = Controls::default();
        let recording = Recording::new(
            controls.command.clone(),
            controls.cwd.clone(),
            "none".into(),
        );
        Self {
            recording,
            controls,
            ui: UiState::default(),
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
        self.recording = Recording::new(
            self.controls.command.clone(),
            self.controls.cwd.clone(),
            "none".into(),
        );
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
        self.recording = Recording::demo();
        self.ui.selected = Some(2);
        self.output.clear();
        self.ui.show_files = false;

        self.ui.timeline = TimelineState::default();
        self.ui.timeline.fit(self.recording.duration_ns);

        self.status = "Synthetic example · no command has been executed".into();
    }

    pub(crate) fn load_demo(&mut self) {
        if self.is_busy() {
            return;
        }
        self.recording = Recording::demo();
        self.status = "Synthetic demo".into();
        self.ui.selected = Some(2);
        self.ui.timeline.fit(self.recording.duration_ns);
    }

    pub(crate) fn open_recording(&mut self, path: &Path) {
        if self.is_busy() {
            return;
        }
        match Recording::load(path) {
            Ok(r) => {
                self.controls.command = r.command.clone();
                self.controls.cwd = r.initial_cwd.clone();
                self.controls.before_commands = r.before_commands.clone();
                self.controls.before_command_input.clear();
                self.recording = r;
                self.controls.file_path = path.display().to_string();
                self.ui.selected = None;
                self.ui.timeline.clear_filter();
                self.output.clear();
                self.ui.timeline.fit(self.recording.duration_ns);
                self.status = format!("Opened {}", path.display());
            }
            Err(e) => self.status = format!("Open failed: {e}"),
        }
    }

    pub(crate) fn save_recording(&mut self, path: &Path) {
        if self.is_busy() {
            return;
        }
        self.status = match self.recording.save(path) {
            Ok(()) => {
                self.controls.file_path = path.display().to_string();
                format!("Saved {}", path.display())
            }
            Err(e) => format!("Save failed: {e}"),
        };
    }
}
