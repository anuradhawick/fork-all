use crate::{
    desktop, icons, inspector,
    timeline::Timeline,
    toolbar::{self, Action, Controls},
};
use eframe::egui;
use fork_all_core::{
    capture::{Capture, CaptureBackend, Message, StraceBackend},
    model::Recording,
    preparation::{self, Preparation},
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
    preparation: Option<(Preparation, Vec<String>)>,
    controls: Controls,
    timeline: Timeline,
    selected: Option<u64>,
    status: String,
    output: String,
    show_files: bool,
    // TODO: figure out a better way to handle system theme not coming
    theme: egui::ThemePreference,
}

impl App {
    pub fn new() -> Self {
        let controls = Controls::default();
        let recording = Recording::new(
            controls.command.clone(),
            controls.cwd.clone(),
            "none".into(),
        );

        Self {
            recording,
            controls,
            capture: None,
            preparation: None,
            timeline: Timeline::default(),
            selected: None,
            status: "Record a command or load an example to begin".into(),
            output: String::new(),
            show_files: false,
            theme: egui::ThemePreference::Dark,
        }
    }

    pub fn record(&mut self, args: Vec<String>) {
        self.controls.command = shell_words::join(args.iter().map(String::as_str));
        self.start(args);
    }

    fn handle_action(&mut self, action: Action) {
        match action {
            Action::AddBeforeCommand => self.add_before_command(),
            Action::RemoveBeforeCommand(index) => {
                self.controls.before_commands.remove(index);
            }
            Action::AddEnvVar => self.add_env_var(),
            Action::RemoveEnvVar(index) => {
                self.controls.env_vars.remove(index);
            }
            Action::Record => match shell_words::split(&self.controls.command) {
                Ok(args) => self.start(args),
                Err(err) => self.status = err.to_string(),
            },
            Action::Stop => self.stop(),
            Action::Demo => self.load_demo(),
            Action::PickDirectory => self.pick_directory(),
            Action::Save => self.save_recording(),
            Action::Open => self.pick_recording(),
            Action::LoadExample => self.load_example(),
            Action::ClearAll => self.clear_all(),
        }
    }

    fn clear_all(&mut self) {
        self.controls.clear_execution();
        self.recording = Recording::new(
            self.controls.command.clone(),
            self.controls.cwd.clone(),
            "none".into(),
        );
        self.timeline = Timeline::default();
        self.selected = None;
        self.output.clear();
        self.show_files = false;
        self.status = "Record a command or load an example to begin".into();
    }

    fn load_example(&mut self) {
        self.controls.load_example();
        self.recording = Recording::demo();
        self.selected = Some(2);
        self.output.clear();
        self.show_files = false;

        self.timeline = Timeline::default();
        self.timeline.fit(self.recording.duration_ns);

        self.status = "Synthetic example · no command has been executed".into();
    }

    fn add_before_command(&mut self) {
        let command = self.controls.before_command_input.trim();
        match shell_words::split(command) {
            Ok(args) if args.first().is_some_and(|program| !program.is_empty()) => {
                self.controls.before_commands.push(command.to_owned());
                self.controls.before_command_input.clear();
                self.status = "Run-before command added".into();
            }
            Ok(_) => self.status = "Enter a run-before command.".into(),
            Err(err) => self.status = format!("Invalid run-before command: {err}"),
        }
    }

    fn add_env_var(&mut self) {
        let Some((key, value)) = self.controls.env_var_input.split_once('=') else {
            self.status = "Enter an environment variable as NAME=value.".into();
            return;
        };

        let key = key.trim();
        if let Some((_, existing_value)) = self
            .controls
            .env_vars
            .iter_mut()
            .find(|(name, _)| name == key)
        {
            *existing_value = value.to_owned();
        } else {
            self.controls
                .env_vars
                .push((key.to_owned(), value.to_owned()));
        }

        self.controls.env_var_input.clear();
    }

    fn stop(&mut self) {
        if let Some((preparation, _)) = &self.preparation {
            preparation.stop();
            self.status = "Stopping run-before command…".into();
        }
        if let Some(capture) = &self.capture {
            capture.stop();
            self.status = "Stopping…".into();
        }
    }

    fn load_demo(&mut self) {
        self.recording = Recording::demo();
        self.status = "Synthetic demo".into();
        self.selected = Some(2);
        self.timeline.fit(self.recording.duration_ns);
    }

    fn pick_directory(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Choose working directory")
            .set_directory(&self.controls.cwd)
            .pick_folder()
        {
            self.controls.cwd = path.display().to_string();
        }
    }

    fn pick_recording(&mut self) {
        if let Some(path) = self
            .recording_dialog()
            .set_title("Open recording")
            .pick_file()
        {
            self.open_recording(&path);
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
                self.controls.command = r.command.clone();
                self.controls.cwd = r.initial_cwd.clone();
                self.controls.before_commands = r.before_commands.clone();
                self.controls.before_command_input.clear();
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
        if self.capture.is_some() || self.preparation.is_some() {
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
        let commands = self
            .controls
            .before_commands
            .iter()
            .map(|command| shell_words::split(command))
            .collect::<Result<Vec<_>, _>>();
        let commands = match commands {
            Ok(commands) => commands,
            Err(err) => {
                self.status = format!("Invalid run-before command: {err}");
                return;
            }
        };
        self.output.clear();
        if !commands.is_empty() {
            let preparation = Preparation::start(
                commands,
                self.controls.env_vars.clone(),
                PathBuf::from(&self.controls.cwd),
            );
            self.preparation = Some((preparation, args));
            self.status = "Running before commands…".into();
            return;
        }
        self.start_capture(args);
    }

    fn start_capture(&mut self, args: Vec<String>) {
        self.recording = Recording::new(
            self.controls.command.clone(),
            self.controls.cwd.clone(),
            "strace".into(),
        );
        self.recording.before_commands = self.controls.before_commands.clone();
        self.capture = Some(StraceBackend.start(
            args,
            self.controls.env_vars.clone(),
            PathBuf::from(&self.controls.cwd),
        ));
        self.selected = None;
        self.timeline.follow = true;
        self.timeline.fit(self.recording.duration_ns);
        self.status = "Recording…".into();
    }

    fn poll(&mut self, ctx: &egui::Context) {
        self.poll_preparation(ctx);
        self.poll_capture(ctx);
    }

    fn poll_preparation(&mut self, ctx: &egui::Context) {
        let mut prepared = None;
        if let Some((preparation, _)) = &self.preparation {
            loop {
                match preparation.messages.try_recv() {
                    Ok(preparation::Message::Output(line)) => {
                        Self::append_output(&mut self.output, &line);
                    }
                    Ok(preparation::Message::Finished(result)) => {
                        prepared = Some(if preparation.cancelled() {
                            Err("Run before cancelled".into())
                        } else {
                            result
                        });
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        prepared = Some(Err("Run-before worker disconnected".into()));
                        break;
                    }
                }
            }
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        if let Some(result) = prepared {
            let (_, args) = self.preparation.take().unwrap();
            match result {
                Ok(()) => self.start_capture(args),
                Err(err) => {
                    self.status = err.clone();
                    Self::append_output(&mut self.output, &format!("{err}\n"));
                }
            }
        }
    }

    fn poll_capture(&mut self, ctx: &egui::Context) {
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
                        Self::append_output(&mut self.output, &line);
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

    fn append_output(output: &mut String, line: &str) {
        output.push_str(line);
        if output.len() > 100_000 {
            let mut i = output.len() - 90_000;
            while !output.is_char_boundary(i) {
                i += 1;
            }
            output.drain(..i);
        }
    }

    fn show_toolbar(&mut self, ui: &mut egui::Ui) {
        let action = egui::Panel::top("top")
            .resizable(false)
            .show(ui, |ui| {
                toolbar::show(
                    ui,
                    &mut self.controls,
                    &self.recording,
                    self.capture.is_some() || self.preparation.is_some(),
                    &self.status,
                    &mut self.theme,
                )
            })
            .inner;
        if let Some(action) = action {
            self.handle_action(action);
        }
    }

    fn show_output(&self, ui: &mut egui::Ui) {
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
    }

    fn show_inspector(&mut self, ui: &mut egui::Ui) {
        egui::Panel::right("inspector")
            .resizable(true)
            .default_size(315.)
            .min_size(220.)
            .show(ui, |ui| {
                inspector::show(ui, &self.recording, self.selected, &mut self.show_files)
            });
    }

    fn show_timeline(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| {
            self.timeline.show(ui, &self.recording, &mut self.selected);
        });
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show_toolbar(ui);
        self.show_output(ui);
        self.show_inspector(ui);
        self.show_timeline(ui);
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
