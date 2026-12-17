use crate::format::format_time;
use eframe::egui;
use fork_all_core::model::Recording;

pub fn show(
    ui: &mut egui::Ui,
    recording: &Recording,
    selected: Option<u64>,
    show_files: &mut bool,
) {
    ui.heading("Process inspector");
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
        .on_hover_text("Operating-system task ID and whether this task was created as a thread.");
        egui::Grid::new("metadata")
            .num_columns(2)
            .spacing([12., 8.])
            .show(ui, |ui| {
                for (key, value, tooltip) in [
                    (
                        "Started",
                        format_time(p.start_ns as f64),
                        "Start time relative to the recording's first captured event.",
                    ),
                    (
                        "Duration",
                        format_time(p.duration(recording.duration_ns) as f64),
                        "Captured wall-clock lifetime. Running tasks use the latest captured event time.",
                    ),
                    (
                        "Exit",
                        p.exit.clone().unwrap_or("running / unknown".into()),
                        "Exit code or terminating signal reported by the collector.",
                    ),
                    (
                        "Parent",
                        p.parent
                            .and_then(|id| recording.processes.get(&id))
                            .map(|p| p.pid.to_string())
                            .unwrap_or("—".into()),
                        "PID of the captured parent task, when known.",
                    ),
                    (
                        "CWD",
                        p.cwd.clone().unwrap_or("unknown".into()),
                        "Last known working directory. Directory tracking is best-effort.",
                    ),
                ] {
                    ui.weak(key).on_hover_text(tooltip);
                    ui.label(value).on_hover_text(tooltip);
                    ui.end_row();
                }
            });
        ui.separator();
        ui.strong("Executions");
        for exec in &p.executions {
            ui.monospace(&exec.executable).on_hover_text("Executable path reported for this execution.");
            ui.label(&exec.arguments).on_hover_text("Command arguments as captured by the tracing backend.");
            ui.weak(exec.cwd.as_deref().unwrap_or("cwd unknown"))
                .on_hover_text("Working directory recorded at the time of this execution.");
            ui.add_space(5.);
        }
        ui.separator();
        ui.checkbox(show_files, format!("File operations ({})", p.files.len()))
            .on_hover_text("Show observed filesystem syscalls for this task. The inspector displays up to 1,000; recordings retain all captured events.");
        if *show_files {
            for f in p.files.iter().take(1000) {
                ui.horizontal(|ui| {
                    ui.weak(format_time(f.at_ns as f64)).on_hover_text("Event time relative to the recording's first captured event.");
                    ui.strong(&f.operation).on_hover_text("Filesystem syscall reported by the collector.");
                });
                ui.monospace(&f.detail).on_hover_text("Captured syscall arguments, including paths and flags.");
                ui.weak(format!("→ {}", f.result)).on_hover_text("Syscall return value or error reported by the collector.");
                ui.separator();
            }
            if p.files.len() > 1000 {
                ui.weak("Showing first 1,000 operations; all are saved.");
            }
        }
    });
}
