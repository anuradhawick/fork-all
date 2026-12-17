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
        ));
        egui::Grid::new("metadata")
            .num_columns(2)
            .spacing([12., 8.])
            .show(ui, |ui| {
                for (key, value) in [
                    ("Started", format_time(p.start_ns as f64)),
                    (
                        "Duration",
                        format_time(p.duration(recording.duration_ns) as f64),
                    ),
                    ("Exit", p.exit.clone().unwrap_or("running / unknown".into())),
                    (
                        "Parent",
                        p.parent
                            .and_then(|id| recording.processes.get(&id))
                            .map(|p| p.pid.to_string())
                            .unwrap_or("—".into()),
                    ),
                    ("CWD", p.cwd.clone().unwrap_or("unknown".into())),
                ] {
                    ui.weak(key);
                    ui.label(value);
                    ui.end_row();
                }
            });
        ui.separator();
        ui.strong("Executions");
        for exec in &p.executions {
            ui.monospace(&exec.executable);
            ui.label(&exec.arguments);
            ui.weak(exec.cwd.as_deref().unwrap_or("cwd unknown"));
            ui.add_space(5.);
        }
        ui.separator();
        ui.checkbox(show_files, format!("File operations ({})", p.files.len()));
        if *show_files {
            for f in p.files.iter().take(1000) {
                ui.horizontal(|ui| {
                    ui.weak(format_time(f.at_ns as f64));
                    ui.strong(&f.operation);
                });
                ui.monospace(&f.detail);
                ui.weak(format!("→ {}", f.result));
                ui.separator();
            }
            if p.files.len() > 1000 {
                ui.weak("Showing first 1,000 operations; all are saved.");
            }
        }
    });
}
