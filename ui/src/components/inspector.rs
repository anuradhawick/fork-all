use crate::format::format_time;
use eframe::egui;
use fork_all_core::model::Recording;

const PID_TOOLTIP: &str = "Operating-system task ID and whether this task was created as a thread.";
const STARTED_TOOLTIP: &str = "Start time relative to the recording's first captured event.";
const DURATION_TOOLTIP: &str =
    "Captured wall-clock lifetime. Running tasks use the latest captured event time.";
const EXIT_TOOLTIP: &str = "Exit code or terminating signal reported by the collector.";
const PARENT_TOOLTIP: &str = "PID of the captured parent task, when known.";
const CWD_TOOLTIP: &str = "Last known working directory. Directory tracking is best-effort.";
const EXECUTABLE_TOOLTIP: &str = "Executable path reported for this execution.";
const ARGUMENTS_TOOLTIP: &str = "Command arguments as captured by the tracing backend.";
const EXECUTION_CWD_TOOLTIP: &str = "Working directory recorded at the time of this execution.";
const FILES_TOOLTIP: &str = "Show observed filesystem syscalls for this task. The inspector displays up to 1,000; recordings retain all captured events.";
const EVENT_TIME_TOOLTIP: &str = "Event time relative to the recording's first captured event.";
const OPERATION_TOOLTIP: &str = "Filesystem syscall reported by the collector.";
const DETAIL_TOOLTIP: &str = "Captured syscall arguments, including paths and flags.";
const RESULT_TOOLTIP: &str = "Syscall return value or error reported by the collector.";

pub fn show(
    ui: &mut egui::Ui,
    recording: Option<&Recording>,
    selected: Option<u64>,
    show_files: &mut bool,
) {
    ui.take_available_width();
    ui.heading("Process inspector");
    let Some(recording) = recording else {
        ui.label("Record a process to inspect.");
        return;
    };
    let Some(p) = selected.and_then(|id| recording.processes.get(&id)) else {
        ui.label("Select a process on the timeline.");
        return;
    };
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.heading(p.name());
        ui.label(format!(
            "PID {}  ·  {}",
            p.pid,
            if p.is_thread { "thread" } else { "process" }
        ))
        .on_hover_text(PID_TOOLTIP);
        egui::Grid::new("metadata")
            .num_columns(2)
            .spacing([12., 8.])
            .show(ui, |ui| {
                for (key, value, tooltip) in [
                    ("Started", format_time(p.start_ns as f64), STARTED_TOOLTIP),
                    (
                        "Duration",
                        format_time(p.duration(recording.duration_ns) as f64),
                        DURATION_TOOLTIP,
                    ),
                    (
                        "Exit",
                        p.exit.clone().unwrap_or("running / unknown".into()),
                        EXIT_TOOLTIP,
                    ),
                    (
                        "Parent",
                        p.parent
                            .and_then(|id| recording.processes.get(&id))
                            .map(|p| p.pid.to_string())
                            .unwrap_or("—".into()),
                        PARENT_TOOLTIP,
                    ),
                    (
                        "CWD",
                        p.cwd.clone().unwrap_or("unknown".into()),
                        CWD_TOOLTIP,
                    ),
                ] {
                    ui.weak(key).on_hover_text(tooltip);
                    ui.add(egui::Label::new(value).wrap())
                        .on_hover_text(tooltip);
                    ui.end_row();
                }
            });
        ui.separator();
        ui.strong("Executions");
        for exec in &p.executions {
            ui.monospace(&exec.executable)
                .on_hover_text(EXECUTABLE_TOOLTIP);
            ui.label(&exec.arguments).on_hover_text(ARGUMENTS_TOOLTIP);
            ui.weak(exec.cwd.as_deref().unwrap_or("cwd unknown"))
                .on_hover_text(EXECUTION_CWD_TOOLTIP);
            ui.add_space(5.);
        }
        ui.separator();
        let Some(files) = &p.files else {
            ui.weak("File events were not captured.");
            return;
        };
        ui.checkbox(show_files, format!("File operations ({})", files.len()))
            .on_hover_text(FILES_TOOLTIP);
        if *show_files {
            for f in files.iter().take(1000) {
                ui.horizontal(|ui| {
                    ui.weak(format_time(f.at_ns as f64))
                        .on_hover_text(EVENT_TIME_TOOLTIP);
                    ui.strong(&f.operation).on_hover_text(OPERATION_TOOLTIP);
                });
                ui.monospace(&f.detail).on_hover_text(DETAIL_TOOLTIP);
                ui.weak(format!("→ {}", f.result))
                    .on_hover_text(RESULT_TOOLTIP);
                ui.separator();
            }
            if files.len() > 1000 {
                ui.weak("Showing first 1,000 operations; all are saved.");
            }
        }
    });
}
