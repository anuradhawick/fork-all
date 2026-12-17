use crate::{format::format_time, icons};
use eframe::egui;
use fork_all_core::model::Recording;
use std::path::PathBuf;

pub struct Controls {
    pub command: String,
    pub cwd: String,
    pub file_path: String,
    pub show_output: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            command: "cargo build --release".into(),
            cwd: std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .display()
                .to_string(),
            file_path: "build.fall".into(),
            show_output: false,
        }
    }
}

pub enum Action {
    Record,
    Stop,
    Demo,
    Save,
    Open,
}

pub fn show(
    ui: &mut egui::Ui,
    controls: &mut Controls,
    recording: &Recording,
    capturing: bool,
    status: &str,
) -> Option<Action> {
    let mut action = None;
    ui.horizontal(|ui| {
        ui.heading("Fork All");
        ui.weak("BUILD PROFILER");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(status);
        });
    });
    ui.add_space(6.);
    ui.horizontal(|ui| {
        ui.label("Command");
        ui.add_enabled(
            !capturing,
            egui::TextEdit::singleline(&mut controls.command).desired_width(400.),
        );
        if ui
            .add_enabled(
                !capturing,
                egui::Button::new((icons::text(icons::RECORD), "Record")),
            )
            .clicked()
        {
            action = Some(Action::Record);
        }
        if ui
            .add_enabled(
                capturing,
                egui::Button::new((icons::text(icons::STOP), "Stop")),
            )
            .clicked()
        {
            action = Some(Action::Stop);
        }
        if ui
            .add_enabled(!capturing, egui::Button::new("Demo"))
            .clicked()
        {
            action = Some(Action::Demo);
        }
    });
    ui.horizontal(|ui| {
        ui.label("Directory");
        ui.add_enabled(
            !capturing,
            egui::TextEdit::singleline(&mut controls.cwd).desired_width(300.),
        );
        ui.label("Recording");
        ui.add(egui::TextEdit::singleline(&mut controls.file_path).desired_width(200.));
        if ui
            .add_enabled(!capturing, egui::Button::new("Save"))
            .clicked()
        {
            action = Some(Action::Save);
        }
        if ui
            .add_enabled(!capturing, egui::Button::new("Open"))
            .clicked()
        {
            action = Some(Action::Open);
        }
    });
    ui.separator();
    ui.horizontal(|ui| {
        ui.strong(format_time(recording.duration_ns as f64));
        ui.separator();
        ui.label(format!("{} tasks", recording.processes.len()));
        ui.separator();
        ui.label(format!(
            "{} file events",
            recording
                .processes
                .values()
                .map(|p| p.files.len())
                .sum::<usize>()
        ));
        ui.separator();
        ui.weak(format!("Backend: {}", recording.backend));
        ui.checkbox(&mut controls.show_output, "Output / diagnostics");
    });
    action
}
