use crate::{
    components::{inspector, timeline, toolbar},
    desktop, icons,
    model::Model,
};
use eframe::egui;
use std::{path::Path, time::Duration};

const OUTPUT_TOOLTIP: &str =
    "Combined command output. This output is bounded in memory and is not saved in the recording.";

pub struct App {
    model: Model,
}

impl App {
    pub fn new() -> Self {
        Self {
            model: Model::new(),
        }
    }

    pub fn record(&mut self, args: &[String], files: bool, memory: bool) {
        self.model.controls.execution.capture_files = files;
        self.model.controls.execution.capture_memory = memory;
        self.model.record(args);
    }

    pub fn open_recording(&mut self, path: &Path) {
        self.model.open_recording(path);
    }

    fn show_toolbar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("top")
            .resizable(false)
            .show(ui, |ui| toolbar::show(ui, &mut self.model));
    }

    fn show_output(&self, ui: &mut egui::Ui) {
        if self.model.ui.show_output {
            egui::Panel::bottom("output")
                .resizable(true)
                .default_size(180.)
                .show(ui, |ui| {
                    ui.heading("Capture output");
                    if let Some(recording) = self.model.recording.as_ref() {
                        for note in &recording.diagnostics {
                            ui.label(note);
                        }
                    }
                    egui::ScrollArea::vertical()
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.monospace(&self.model.output)
                                .on_hover_text(OUTPUT_TOOLTIP);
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
                inspector::show(
                    ui,
                    self.model.recording.as_ref(),
                    self.model.ui.selected,
                    &mut self.model.ui.show_files,
                )
            });
    }

    fn show_timeline(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| {
            timeline::show(
                ui,
                &mut self.model.ui.timeline,
                self.model.recording.as_ref(),
                &mut self.model.ui.selected,
            );
        });
    }
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "preferences", &self.model.preferences);
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.model.poll();
        if self.model.is_busy() || self.model.is_loading() {
            ctx.request_repaint_after(Duration::from_millis(10));
        }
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
            let mut app = app;
            icons::install(&cc.egui_ctx);

            if let Some(storage) = cc.storage {
                app.model.preferences =
                    eframe::get_value(storage, "preferences").unwrap_or_default();
            }
            cc.egui_ctx.set_theme(app.model.preferences.theme);

            Ok(Box::new(app))
        }),
    )
}
