use crate::{format::format_time, icons};
use eframe::egui;
use fork_all_core::model::Recording;
use std::path::PathBuf;

const COMMAND_TOOLTIP: &str = concat!(
    "Command to profile. Arguments use shell-style quoting; ",
    "use sh -c for pipelines or redirection.",
);
const STOP_TOOLTIP: &str = concat!(
    "Stop recording and terminate the original process group. ",
    "Detached descendants may survive.",
);
const RECORDING_TOOLTIP: &str = concat!(
    "Recording path used to initialize the Save and Open file pickers. ",
    "Recordings use the .fall extension.",
);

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
    PickDirectory,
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
            ui.label(status)
                .on_hover_text("Current recording or file operation status. See Output / diagnostics for capture details.");
        });
    });
    ui.add_space(6.);
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), icons::BUTTON_HEIGHT),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.label("Command");
            ui.add_enabled(
                !capturing,
                egui::TextEdit::singleline(&mut controls.command)
                    .desired_width(400.)
                    .align(egui::Align2::LEFT_CENTER)
                    .margin(egui::Margin::symmetric(4, 6))
                    .min_size(egui::vec2(0., icons::BUTTON_HEIGHT)),
            )
            .on_hover_text(COMMAND_TOOLTIP)
            .on_disabled_hover_text("Stop the current recording before changing the command.");
            if ui
                .add_enabled(
                    !capturing,
                    egui::Button::new((icons::text(icons::RECORD), "Record")),
                )
                .on_hover_text("Start recording this command and its descendant processes.")
                .on_disabled_hover_text("A recording is already running.")
                .clicked()
            {
                action = Some(Action::Record);
            }
            if ui
                .add_enabled(
                    capturing,
                    egui::Button::new((icons::text(icons::STOP), "Stop")),
                )
                .on_hover_text(STOP_TOOLTIP)
                .on_disabled_hover_text("No recording is running.")
                .clicked()
            {
                action = Some(Action::Stop);
            }
            if ui
                .add_enabled(!capturing, egui::Button::new("Demo"))
                .on_hover_text("Load the bundled synthetic recording to explore the timeline.")
                .on_disabled_hover_text("Stop the current recording before loading the demo.")
                .clicked()
            {
                action = Some(Action::Demo);
            }
        },
    );
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), icons::BUTTON_HEIGHT),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.label("Directory");
            ui.add_enabled(
                !capturing,
                egui::TextEdit::singleline(&mut controls.cwd)
                    .desired_width(300.)
                    .align(egui::Align2::LEFT_CENTER)
                    .margin(egui::Margin::symmetric(4, 6))
                    .min_size(egui::vec2(0., icons::BUTTON_HEIGHT)),
            )
            .on_hover_text("Working directory for the command being recorded.")
            .on_disabled_hover_text("Stop recording before changing the working directory.");
            if icons::button(
                ui,
                !capturing,
                icons::OPEN,
                "Choose directory",
                "Choose the working directory for the command.",
            )
            .clicked()
            {
                action = Some(Action::PickDirectory);
            }
            ui.label("Recording");
            ui.add(
                egui::TextEdit::singleline(&mut controls.file_path)
                    .desired_width(200.)
                    .align(egui::Align2::LEFT_CENTER)
                    .margin(egui::Margin::symmetric(4, 6))
                    .min_size(egui::vec2(0., icons::BUTTON_HEIGHT)),
            )
            .on_hover_text(RECORDING_TOOLTIP);
            if icons::button(
                ui,
                !capturing,
                icons::SAVE,
                "Save recording",
                "Save recording — choose a .fall file. Available when capture has stopped.",
            )
            .clicked()
            {
                action = Some(Action::Save);
            }
            if icons::button(
                ui,
                !capturing,
                icons::OPEN,
                "Open recording",
                "Open recording — choose a saved .fall file. Available when capture has stopped.",
            )
            .clicked()
            {
                action = Some(Action::Open);
            }
        },
    );
    ui.separator();
    ui.horizontal(|ui| {
        ui.strong(format_time(recording.duration_ns as f64))
            .on_hover_text(
                "Elapsed time covered by captured events, including hidden or filtered tasks.",
            );
        ui.separator();
        ui.label(format!("{} tasks", recording.processes.len()))
            .on_hover_text("Total captured tasks, including processes and threads.");
        ui.separator();
        ui.label(format!(
            "{} file events",
            recording
                .processes
                .values()
                .map(|p| p.files.len())
                .sum::<usize>()
        ))
        .on_hover_text("Total observed filesystem syscall events across all captured tasks.");
        ui.separator();
        ui.weak(format!("Backend: {}", recording.backend))
            .on_hover_text(
                "Collector used for this recording. Synthetic means demonstration data.",
            );
        ui.checkbox(&mut controls.show_output, "Output / diagnostics")
            .on_hover_text("Show captured command output, tracing warnings, and collector errors.");
    });
    action
}
