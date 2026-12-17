use crate::{format::format_time, icons};
use eframe::egui;
use fork_all_core::model::Recording;
use std::path::PathBuf;

const STATUS_TOOLTIP: &str =
    "Current recording or file operation status. See Output / diagnostics for capture details.";
const COMMAND_DISABLED_TOOLTIP: &str = "Stop the current recording before changing the command.";
const RECORD_TOOLTIP: &str = "Start recording this command and its descendant processes.";
const RECORD_DISABLED_TOOLTIP: &str = "A recording is already running.";
const STOP_DISABLED_TOOLTIP: &str = "No recording is running.";
const DEMO_TOOLTIP: &str = "Load the bundled synthetic recording to explore the timeline.";
const DEMO_DISABLED_TOOLTIP: &str = "Stop the current recording before loading the demo.";
const DIRECTORY_TOOLTIP: &str = "Working directory for the command being recorded.";
const DIRECTORY_DISABLED_TOOLTIP: &str = "Stop recording before changing the working directory.";
const PICK_DIRECTORY_TOOLTIP: &str = "Choose the working directory for the command.";
const SAVE_TOOLTIP: &str =
    "Save recording — choose a .fall file. Available when capture has stopped.";
const OPEN_TOOLTIP: &str =
    "Open recording — choose a saved .fall file. Available when capture has stopped.";
const DURATION_TOOLTIP: &str =
    "Elapsed time covered by captured events, including hidden or filtered tasks.";
const TASKS_TOOLTIP: &str = "Total captured tasks, including processes and threads.";
const FILES_TOOLTIP: &str = "Total observed filesystem syscall events across all captured tasks.";
const BACKEND_TOOLTIP: &str =
    "Collector used for this recording. Synthetic means demonstration data.";
const OUTPUT_TOOLTIP: &str =
    "Show captured command output, tracing warnings, and collector errors.";
const BEFORE_TOOLTIP: &str =
    "Run this command in the working directory before profiling. Commands run in order.";
const ADD_BEFORE_TOOLTIP: &str = "Add the command to the run-before list.";
const REMOVE_BEFORE_TOOLTIP: &str = "Remove this run-before command.";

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
    pub before_input: String,
    pub before_commands: Vec<String>,
    pub cwd: String,
    pub file_path: String,
    pub show_output: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            command: "cargo build --release".into(),
            before_input: String::new(),
            before_commands: Vec::new(),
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
    AddBefore,
    RemoveBefore(usize),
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
            ui.label(status).on_hover_text(STATUS_TOOLTIP);
        });
    });
    ui.add_space(6.);
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), icons::BUTTON_HEIGHT),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            field_label(ui, "Run before");
            let input = ui.add_enabled(
                !capturing,
                egui::TextEdit::singleline(&mut controls.before_input)
                    .desired_width(400.)
                    .align(egui::Align2::LEFT_CENTER)
                    .margin(egui::Margin::symmetric(4, 6))
                    .min_size(egui::vec2(0., icons::BUTTON_HEIGHT)),
            );
            if input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !capturing {
                action = Some(Action::AddBefore);
            }
            input.on_hover_text(BEFORE_TOOLTIP);
            if icons::button(
                ui,
                !capturing && !controls.before_input.trim().is_empty(),
                icons::ADD,
                "Add run-before command",
                ADD_BEFORE_TOOLTIP,
            )
            .clicked()
            {
                action = Some(Action::AddBefore);
            }
        },
    );
    for (index, command) in controls.before_commands.iter().enumerate() {
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), icons::BUTTON_HEIGHT),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                field_label(ui, if index == 0 { "Run order" } else { "" });
                let mut text = command.as_str();
                ui.add(
                    egui::TextEdit::singleline(&mut text)
                        .desired_width(400.)
                        .align(egui::Align2::LEFT_CENTER)
                        .margin(egui::Margin::symmetric(4, 6))
                        .min_size(egui::vec2(0., icons::BUTTON_HEIGHT)),
                )
                .on_hover_text(command);
                if icons::button(
                    ui,
                    !capturing,
                    icons::CLEAR,
                    "Remove run-before command",
                    REMOVE_BEFORE_TOOLTIP,
                )
                .clicked()
                {
                    action = Some(Action::RemoveBefore(index));
                }
            },
        );
    }
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), icons::BUTTON_HEIGHT),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            field_label(ui, "Command");
            ui.add_enabled(
                !capturing,
                egui::TextEdit::singleline(&mut controls.command)
                    .desired_width(400.)
                    .align(egui::Align2::LEFT_CENTER)
                    .margin(egui::Margin::symmetric(4, 6))
                    .min_size(egui::vec2(0., icons::BUTTON_HEIGHT)),
            )
            .on_hover_text(COMMAND_TOOLTIP)
            .on_disabled_hover_text(COMMAND_DISABLED_TOOLTIP);
            if ui
                .add_enabled(
                    !capturing,
                    egui::Button::new((icons::text(icons::RECORD), "Record")),
                )
                .on_hover_text(RECORD_TOOLTIP)
                .on_disabled_hover_text(RECORD_DISABLED_TOOLTIP)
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
                .on_disabled_hover_text(STOP_DISABLED_TOOLTIP)
                .clicked()
            {
                action = Some(Action::Stop);
            }
            if ui
                .add_enabled(!capturing, egui::Button::new("Demo"))
                .on_hover_text(DEMO_TOOLTIP)
                .on_disabled_hover_text(DEMO_DISABLED_TOOLTIP)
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
            field_label(ui, "Directory");
            ui.add_enabled(
                !capturing,
                egui::TextEdit::singleline(&mut controls.cwd)
                    .desired_width(300.)
                    .align(egui::Align2::LEFT_CENTER)
                    .margin(egui::Margin::symmetric(4, 6))
                    .min_size(egui::vec2(0., icons::BUTTON_HEIGHT)),
            )
            .on_hover_text(DIRECTORY_TOOLTIP)
            .on_disabled_hover_text(DIRECTORY_DISABLED_TOOLTIP);
            if icons::button(
                ui,
                !capturing,
                icons::OPEN,
                "Choose directory",
                PICK_DIRECTORY_TOOLTIP,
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
            if icons::button(ui, !capturing, icons::SAVE, "Save recording", SAVE_TOOLTIP).clicked()
            {
                if !controls.file_path.ends_with(".fall") {
                    controls.file_path.push_str(".fall");
                }
                action = Some(Action::Save);
            }
            if icons::button(ui, !capturing, icons::OPEN, "Open recording", OPEN_TOOLTIP).clicked()
            {
                action = Some(Action::Open);
            }
        },
    );
    ui.separator();
    ui.horizontal(|ui| {
        ui.strong(format_time(recording.duration_ns as f64))
            .on_hover_text(DURATION_TOOLTIP);
        ui.separator();
        ui.label(format!("{} tasks", recording.processes.len()))
            .on_hover_text(TASKS_TOOLTIP);
        ui.separator();
        ui.label(format!(
            "{} file events",
            recording
                .processes
                .values()
                .map(|p| p.files.len())
                .sum::<usize>()
        ))
        .on_hover_text(FILES_TOOLTIP);
        ui.separator();
        ui.weak(format!("Backend: {}", recording.backend))
            .on_hover_text(BACKEND_TOOLTIP);
        ui.checkbox(&mut controls.show_output, "Output / diagnostics")
            .on_hover_text(OUTPUT_TOOLTIP);
    });
    action
}

fn field_label(ui: &mut egui::Ui, label: &str) {
    ui.allocate_ui_with_layout(
        egui::vec2(85., icons::BUTTON_HEIGHT),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(85.);
            ui.label(label);
        },
    );
}
