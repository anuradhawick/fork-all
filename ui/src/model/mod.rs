//! Application state and operations shared by the views.
mod controls;
mod execution;
mod preferences;
mod timeline;

pub(crate) use controls::Controls;
use preferences::Preferences;
pub(crate) use timeline::TimelineState;

use fork_all_core::{capture::Capture, model::Recording, preparation::Preparation};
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
    loading: Option<std::sync::mpsc::Receiver<std::io::Result<Recording>>>,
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
            loading: None,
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

    pub(crate) fn is_loading(&self) -> bool {
        self.loading.is_some()
    }

    pub(crate) fn open_recording(&mut self, path: &Path) {
        if self.is_busy() || self.is_loading() {
            return;
        }

        let path = path.to_owned();
        let (tx, rx) = std::sync::mpsc::channel();

        self.status = format!("Loading {}…", path.display());
        self.loading = Some(rx);

        std::thread::spawn(move || {
            let result = Recording::load(&path);
            let _ = tx.send(result);
        });
    }

    fn poll_loading(&mut self) {
        use std::sync::mpsc::TryRecvError;

        let result = match self.loading.as_ref().map(|rx| rx.try_recv()) {
            None | Some(Err(TryRecvError::Empty)) => return,
            Some(Ok(result)) => result,
            Some(Err(TryRecvError::Disconnected)) => {
                Err(std::io::Error::other("Loading worker disconnected"))
            }
        };

        // Clear loading on success, failure, or disconnection.
        self.loading = None;

        match result {
            Ok(loaded) => {
                let duration = loaded.duration_ns;

                self.controls.execution = loaded.execution.clone();
                self.controls.env_var_input.clear();
                self.controls.before_command_input.clear();

                if let Some(old) = self.recording.replace(loaded) {
                    std::thread::spawn(move || drop(old));
                }

                self.ui.selected = None;
                self.ui.timeline.clear_filter();
                self.ui.timeline.fit(duration);
                self.output.clear();
                self.status = "Recording loaded".into();
            }
            Err(error) => {
                self.status = format!("Open failed: {error}");
            }
        }
    }

    pub(crate) fn save_recording(&mut self, path: &Path) {
        if self.is_busy() {
            return;
        }
        self.status = if let Some(recording) = self.recording.as_ref() {
            match recording.save(path) {
                Ok(()) => {
                    format!("Saved {}", path.display())
                }
                Err(e) => format!("Save failed: {e}"),
            }
        } else {
            "Recording not inited".to_string()
        }
    }
}
