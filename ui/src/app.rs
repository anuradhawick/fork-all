use crate::{
    desktop, icons, inspector,
    timeline::Timeline,
    toolbar::{self, Action, Controls},
};
use eframe::egui;
use fork_all_core::{
    capture::{Capture, CaptureBackend, Message, StraceBackend},
    model::Recording,
};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

const OUTPUT_TOOLTIP: &str =
    "Combined command output. This output is bounded in memory and is not saved in the recording.";

pub struct App {
    recording: Recording,
    capture: Option<Capture>,
    controls: Controls,
    timeline: Timeline,
    selected: Option<u64>,
    status: String,
    output: String,
    show_files: bool,
}

impl App {
    pub fn new() -> Self {
        Self {
            recording: Recording::demo(),
            capture: None,
            controls: Controls::default(),
            timeline: Timeline::default(),
            selected: Some(2),
            status: "Synthetic demo · record a command to begin".into(),
            output: String::new(),
            show_files: true,
        }
    }

    pub fn record(&mut self, args: Vec<String>) {
        self.controls.command = shell_words::join(args.iter().map(String::as_str));
        self.start(args);
    }

    fn handle_action(&mut self, action: Action) {
        match action {
            Action::Record => match shell_words::split(&self.controls.command) {
                Ok(args) => self.start(args),
                Err(err) => self.status = err.to_string(),
            },
            Action::Stop => {
                if let Some(capture) = &self.capture {
                    capture.stop();
                    self.status = "Stopping…".into();
                }
            }
            Action::Demo => {
                self.recording = Recording::demo();
                self.status = "Synthetic demo".into();
                self.selected = Some(2);
                self.timeline.fit(self.recording.duration_ns);
            }
            Action::PickDirectory => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Choose working directory")
                    .set_directory(&self.controls.cwd)
                    .pick_folder()
                {
                    self.controls.cwd = path.display().to_string();
                }
            }
            Action::Save => self.save_recording(),
            Action::Open => {
                if let Some(path) = self
                    .recording_dialog()
                    .set_title("Open recording")
                    .pick_file()
                {
                    self.open_recording(&path);
                }
            }
        }
    }

    fn recording_dialog(&self) -> rfd::FileDialog {
        let path = std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(&self.controls.file_path);
        let mut dialog = rfd::FileDialog::new().add_filter("Fork All recording", &["fall"]);
        if let Some(parent) = path.parent() {
            dialog = dialog.set_directory(parent);
        }
        if let Some(name) = path.file_name() {
            dialog = dialog.set_file_name(name.to_string_lossy());
        }
        dialog
    }

    fn save_recording(&mut self) {
        let Some(mut path) = self
            .recording_dialog()
            .set_title("Save recording")
            .save_file()
        else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("fall");
        }
        self.status = match self.recording.save(&path) {
            Ok(()) => {
                self.controls.file_path = path.display().to_string();
                format!("Saved {}", path.display())
            }
            Err(e) => format!("Save failed: {e}"),
        };
    }

    pub fn open_recording(&mut self, path: &Path) {
        match Recording::load(path) {
            Ok(r) => {
                self.recording = r;
                self.controls.file_path = path.display().to_string();
                self.selected = None;
                self.timeline.clear_filter();
                self.output.clear();
                self.timeline.fit(self.recording.duration_ns);
                self.status = format!("Opened {}", path.display());
            }
            Err(e) => self.status = format!("Open failed: {e}"),
        }
    }

    fn start(&mut self, args: Vec<String>) {
        if self.capture.is_some() {
            return;
        }
        if args.is_empty() {
            self.status = "Enter a command.".into();
            return;
        }
        if !Path::new(&self.controls.cwd).is_dir() {
            self.status = "Working directory does not exist.".into();
            return;
        }
        self.recording = Recording::new(
            self.controls.command.clone(),
            self.controls.cwd.clone(),
            "strace".into(),
        );
        self.capture = Some(StraceBackend.start(args, PathBuf::from(&self.controls.cwd)));
        self.selected = None;
        self.output.clear();
        self.timeline.follow = true;
        self.timeline.fit(self.recording.duration_ns);
        self.status = "Recording…".into();
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let mut finished = false;
        if let Some(capture) = &self.capture {
            for _ in 0..64 {
                match capture.messages.try_recv() {
                    Ok(Message::Events(events)) => {
                        for event in events {
                            self.recording.apply(event);
                        }
                    }
                    Ok(Message::Output(line)) => {
                        self.output.push_str(&line);
                        if self.output.len() > 100_000 {
                            let mut i = self.output.len() - 90_000;
                            while !self.output.is_char_boundary(i) {
                                i += 1;
                            }
                            self.output.drain(..i);
                        }
                    }
                    Ok(Message::Finished {
                        success,
                        diagnostics,
                    }) => {
                        self.recording.complete = success;
                        self.recording.diagnostics = diagnostics;
                        self.status = if success {
                            "Recording completed"
                        } else {
                            "Recording ended with warnings or errors"
                        }
                        .into();
                        finished = true;
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        finished = true;
                        self.status = "Collector disconnected".into();
                        break;
                    }
                }
            }
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        if self.capture.is_some() && self.timeline.follow {
            self.timeline.fit(self.recording.duration_ns);
        }
        if finished {
            self.capture = None;
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let action = egui::Panel::top("top")
            .resizable(false)
            .show(ui, |ui| {
                toolbar::show(
                    ui,
                    &mut self.controls,
                    &self.recording,
                    self.capture.is_some(),
                    &self.status,
                )
            })
            .inner;
        if let Some(action) = action {
            self.handle_action(action);
        }
        if self.controls.show_output {
            egui::Panel::bottom("output")
                .resizable(true)
                .default_size(180.)
                .show(ui, |ui| {
                    ui.heading("Capture output");
                    for note in &self.recording.diagnostics {
                        ui.label(note);
                    }
                    egui::ScrollArea::vertical()
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.monospace(&self.output).on_hover_text(OUTPUT_TOOLTIP);
                        });
                });
        }
        egui::Panel::right("inspector")
            .resizable(true)
            .default_size(315.)
            .min_size(220.)
            .show(ui, |ui| {
                inspector::show(ui, &self.recording, self.selected, &mut self.show_files)
            });
        egui::CentralPanel::default().show(ui, |ui| {
            self.timeline.show(ui, &self.recording, &mut self.selected);
        });
    }
}

pub fn run(app: App) -> eframe::Result<()> {
    eframe::run_native(
        "Fork All",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_app_id(desktop::APP_ID)
                .with_icon(
                    eframe::icon_data::from_png_bytes(desktop::ICON_PNG)
                        .expect("valid embedded app icon"),
                )
                .with_inner_size([1280., 790.])
                .with_min_inner_size([800., 480.]),
            ..Default::default()
        },
        Box::new(move |cc| {
            icons::install(&cc.egui_ctx);
            cc.egui_ctx.set_theme(egui::ThemePreference::System);
            Ok(Box::new(app))
        }),
    )
}
