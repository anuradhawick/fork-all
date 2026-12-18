use crate::{desktop, format::format_time, icons};
use eframe::egui::{self, Id};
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
const ENV_VAR_TOOLTIP: &str =
    "This will be set as an environment variable for the executed binary.";
const ADD_BEFORE_TOOLTIP: &str = "Add the command to the run-before list.";
const ADD_ENV_VAR_TOOLTIP: &str = "Add the KEY=VALUE to the list of environment variables to set.";
const REMOVE_BEFORE_TOOLTIP: &str = "Remove this run-before command.";
const REMOVE_ENV_VAR_TOOLTIP: &str = "Remove this environment variable.";
const LOAD_EXAMPLE_TOOLTIP: &str = "Load a synthetic timeline and example execution settings. Replaces the current recording without running commands.";
const CLEAR_ALL_TOOLTIP: &str =
    "Clear the timeline, output, command, run-before commands, and environment variables.";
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
    pub env_var_input: String,
    pub before_command_input: String,
    pub before_commands: Vec<String>,
    pub env_vars: Vec<(String, String)>,
    pub cwd: String,
    pub file_path: String,
    pub show_output: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            command: String::new(),
            env_var_input: String::new(),
            before_command_input: String::new(),
            before_commands: Vec::new(),
            env_vars: Vec::new(),
            cwd: std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .display()
                .to_string(),
            file_path: "build.fall".into(),
            show_output: false,
        }
    }
}

impl Controls {
    pub fn clear_execution(&mut self) {
        self.command.clear();
        self.before_commands.clear();
        self.env_vars.clear();
        self.before_command_input.clear();
        self.env_var_input.clear();
    }

    pub fn load_example(&mut self) {
        self.command = "cargo build --release".into();
        self.before_commands = vec!["pwd".into(), "cargo --version".into()];
        self.env_vars = vec![
            ("DEBUG".into(), "1".into()),
            ("RUST_BACKTRACE".into(), "1".into()),
        ];
        self.before_command_input.clear();
        self.env_var_input.clear();
    }
}

pub enum Action {
    AddBeforeCommand,
    RemoveBeforeCommand(usize),
    AddEnvVar,
    RemoveEnvVar(usize),
    Record,
    Stop,
    Demo,
    PickDirectory,
    Save,
    Open,
    LoadExample,
    ClearAll,
}

pub fn show(
    ui: &mut egui::Ui,
    controls: &mut Controls,
    recording: &Recording,
    capturing: bool,
    status: &str,
    theme: &mut egui::ThemePreference,
) -> Option<Action> {
    show_header(ui, status, theme);
    ui.add_space(6.);

    let pre_action = show_pre_configs(ui, controls, capturing);
    ui.separator();
    let command_action = show_command(ui, controls, capturing);
    ui.separator();
    let paths_action = show_paths(ui, controls, capturing);

    show_status(ui, controls, recording);

    pre_action.or(command_action).or(paths_action)
}

fn show_header(ui: &mut egui::Ui, status: &str, theme: &mut egui::ThemePreference) {
    let logo = logo(ui.ctx());
    let size = ui.text_style_height(&egui::TextStyle::Heading) * 3.0;

    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), size),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            let response = ui.add(
                egui::Image::new((logo.id(), egui::vec2(size, size))).sense(egui::Sense::click()),
            );
            ui.heading("Fork All");
            ui.weak("BUILD PROFILER");

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                theme_button(ui, theme);
                ui.label(status).on_hover_text(STATUS_TOOLTIP);
            });

            if response.clicked() {
                ui.ctx()
                    .open_url(egui::OpenUrl::new_tab("https://anuradhawick.com/fork-all"));
            }
            response.on_hover_cursor(egui::CursorIcon::PointingHand);
        },
    );
}

fn show_pre_configs(ui: &mut egui::Ui, controls: &mut Controls, capturing: bool) -> Option<Action> {
    let painter = ui.painter().clone();
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.columns(2, |columns| {
        let env_action = show_env_vars(&mut columns[0], controls, capturing);
        let before_action = show_before_commands(&mut columns[1], controls, capturing);
        let left = columns[0].min_rect();
        let right = columns[1].min_rect();
        let divider_x = (columns[0].max_rect().right() + columns[1].max_rect().left()) / 2.;
        painter.vline(
            divider_x,
            left.top().min(right.top())..=left.bottom().max(right.bottom()),
            stroke,
        );
        env_action.or(before_action)
    })
}

fn show_env_vars(ui: &mut egui::Ui, controls: &mut Controls, capturing: bool) -> Option<Action> {
    let mut action = None;
    let width = execution_field_width(ui);
    field_row(ui, |ui| {
        field_label(ui, "Env variables");
        let input = ui.add_enabled(!capturing, field_edit(&mut controls.env_var_input, width));
        if input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !capturing {
            action = Some(Action::AddEnvVar);
        }
        input.on_hover_text(ENV_VAR_TOOLTIP);
        if icons::button(
            ui,
            !capturing && !controls.env_var_input.trim().is_empty(),
            icons::ADD,
            "Add environment variable",
            ADD_ENV_VAR_TOOLTIP,
        )
        .clicked()
        {
            action = Some(Action::AddEnvVar);
        }
    });
    for (index, (key, value)) in controls.env_vars.iter().enumerate() {
        field_row(ui, |ui| {
            field_label(ui, if index == 0 { "Env vars" } else { "" });
            let mut key = key.as_str();
            let mut eq = "=";
            let mut value = value.as_str();

            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = 0.;

                ui.add(field_edit(&mut key, (width - 24.).max(0.) * 0.4))
                    .on_hover_text(key);
                ui.add(field_edit(&mut eq, 24.));
                ui.add(field_edit(&mut value, (width - 24.).max(0.) * 0.6))
                    .on_hover_text(value);
            });

            if icons::button(
                ui,
                !capturing,
                icons::CLEAR,
                "Remove environment variable",
                REMOVE_ENV_VAR_TOOLTIP,
            )
            .clicked()
            {
                action = Some(Action::RemoveEnvVar(index));
            }
        });
    }
    action
}

fn show_before_commands(
    ui: &mut egui::Ui,
    controls: &mut Controls,
    capturing: bool,
) -> Option<Action> {
    let mut action = None;
    let width = execution_field_width(ui);
    field_row(ui, |ui| {
        field_label(ui, "Run before");
        let input = ui.add_enabled(
            !capturing,
            field_edit(&mut controls.before_command_input, width),
        );
        if input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !capturing {
            action = Some(Action::AddBeforeCommand);
        }
        input.on_hover_text(BEFORE_TOOLTIP);
        if icons::button(
            ui,
            !capturing && !controls.before_command_input.trim().is_empty(),
            icons::ADD,
            "Add run-before command",
            ADD_BEFORE_TOOLTIP,
        )
        .clicked()
        {
            action = Some(Action::AddBeforeCommand);
        }
    });
    for (index, command) in controls.before_commands.iter().enumerate() {
        field_row(ui, |ui| {
            field_label(ui, if index == 0 { "Run order" } else { "" });
            let mut text = command.as_str();
            ui.add(field_edit(&mut text, width)).on_hover_text(command);
            if icons::button(
                ui,
                !capturing,
                icons::CLEAR,
                "Remove run-before command",
                REMOVE_BEFORE_TOOLTIP,
            )
            .clicked()
            {
                action = Some(Action::RemoveBeforeCommand(index));
            }
        });
    }
    action
}

fn execution_field_width(ui: &egui::Ui) -> f32 {
    // TextEdit desired_width includes its padding; reserve only the surrounding widgets.
    (ui.available_width() - 85. - icons::button_width(ui) - ui.spacing().item_spacing.x * 2.)
        .max(0.)
}

fn show_command(ui: &mut egui::Ui, controls: &mut Controls, capturing: bool) -> Option<Action> {
    let mut action = None;
    field_row(ui, |ui| {
        field_label(ui, "Command");
        ui.add_enabled(!capturing, field_edit(&mut controls.command, 400.))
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
    });
    action
}

fn show_paths(ui: &mut egui::Ui, controls: &mut Controls, capturing: bool) -> Option<Action> {
    let mut action = None;
    field_row(ui, |ui| {
        field_label(ui, "Directory");
        ui.add_enabled(!capturing, field_edit(&mut controls.cwd, 400.))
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
        ui.add(field_edit(&mut controls.file_path, 400.))
            .on_hover_text(RECORDING_TOOLTIP);
        if icons::button(ui, !capturing, icons::SAVE, "Save recording", SAVE_TOOLTIP).clicked() {
            if !controls.file_path.ends_with(".fall") {
                controls.file_path.push_str(".fall");
            }
            action = Some(Action::Save);
        }
        if icons::button(ui, !capturing, icons::OPEN, "Open recording", OPEN_TOOLTIP).clicked() {
            action = Some(Action::Open);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icons::button(ui, !capturing, icons::CLEAR_ALL, "Clear", CLEAR_ALL_TOOLTIP).clicked()
            {
                action = Some(Action::ClearAll);
            }
            if icons::button(
                ui,
                !capturing,
                icons::EXAMPLE,
                "Load example",
                LOAD_EXAMPLE_TOOLTIP,
            )
            .clicked()
            {
                action = Some(Action::LoadExample);
            }
        });
    });
    action
}

fn show_status(ui: &mut egui::Ui, controls: &mut Controls, recording: &Recording) {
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
}

fn theme_button(ui: &mut egui::Ui, theme: &mut egui::ThemePreference) {
    use egui::ThemePreference::{Dark, Light, System};

    // TODO: figure out a better way to handle system theme not coming
    let (icon, next, tooltip) = match *theme {
        System => (icons::THEME_SYSTEM, Dark, "System · switch to Light"),
        Light => (icons::THEME_LIGHT, Dark, "Light · switch to Dark"),
        Dark => (icons::THEME_DARK, Light, "Dark · switch to System"),
    };

    if icons::button(ui, true, icon, "Toggle theme", tooltip).clicked() {
        *theme = next;
        ui.ctx().set_theme(next);
    }
}

fn logo(ctx: &egui::Context) -> egui::TextureHandle {
    let id = Id::unique("fork_all_toolbar_logo");

    let cached = ctx.data_mut(|data| data.get_temp::<egui::TextureHandle>(id));

    if let Some(texture) = cached {
        return texture;
    }

    let icon = eframe::icon_data::from_png_bytes(desktop::ICON_PNG).expect("valid icon");

    let image = egui::ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize],
        &icon.rgba,
    );

    let texture = ctx.load_texture("fork-all-logo", image, Default::default());

    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));

    texture
}

fn field_row(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), icons::BUTTON_HEIGHT),
        egui::Layout::left_to_right(egui::Align::Center),
        contents,
    );
}

fn field_edit(text: &mut dyn egui::TextBuffer, width: f32) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text)
        .desired_width(width)
        .align(egui::Align2::LEFT_CENTER)
        .margin(egui::Margin::symmetric(4, 6))
        .min_size(egui::vec2(0., icons::BUTTON_HEIGHT))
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

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn execution_columns_fit() {
        for width in [800., 1280., 1920.] {
            let ctx = egui::Context::default();
            let mut controls = Controls::default();
            icons::install(&ctx);
            for _ in 0..2 {
                ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 900.),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        egui::Panel::top("test_toolbar").show(ui, |ui| {
                            let mut theme = egui::ThemePreference::Dark;
                            show_header(
                                ui,
                                "Synthetic demo · record a command to begin",
                                &mut theme,
                            );
                            ui.columns(2, |columns| {
                                for (index, column) in columns.iter_mut().enumerate() {
                                    let bounds = column.max_rect();
                                    if index == 0 {
                                        show_env_vars(column, &mut controls, false);
                                    } else {
                                        show_before_commands(column, &mut controls, false);
                                    }
                                    assert!(
                                        column.min_rect().right() <= bounds.right() + 1.
                                            && column.min_rect().right() <= width + 1.,
                                        "window {width}, column {index}: {:?} exceeds {bounds:?}",
                                        column.min_rect()
                                    );
                                }
                            });
                        });
                    },
                )
                .drop_without_applying_deltas();
            }
        }
    }
}
