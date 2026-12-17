use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use fork_all_core::{
    capture::{Capture, CaptureBackend, Message, StraceBackend},
    model::Recording,
};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

mod desktop;

struct App {
    recording: Recording,
    capture: Option<Capture>,
    command: String,
    cwd: String,
    file_path: String,
    filter: String,
    selected: Option<u64>,
    show_threads: bool,
    start_ns: f64,
    span_ns: f64,
    follow: bool,
    status: String,
    output: String,
    show_output: bool,
    show_files: bool,
}
impl App {
    fn new() -> Self {
        let cwd = std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .display()
            .to_string();
        Self {
            recording: Recording::demo(),
            capture: None,
            command: "cargo build --release".into(),
            cwd,
            file_path: "build.fall".into(),
            filter: String::new(),
            selected: Some(2),
            show_threads: false,
            start_ns: 0.,
            span_ns: 7e9,
            follow: true,
            status: "Synthetic demo · record a command to begin".into(),
            output: String::new(),
            show_output: false,
            show_files: true,
        }
    }
    fn fit(&mut self) {
        self.start_ns = 0.;
        self.span_ns = (self.recording.duration_ns as f64 * 1.025).max(1e6);
    }
    fn recording_dialog(&self) -> rfd::FileDialog {
        let path = std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(&self.file_path);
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
                self.file_path = path.display().to_string();
                format!("Saved {}", path.display())
            }
            Err(e) => format!("Save failed: {e}"),
        };
    }
    fn open_recording(&mut self, path: &Path) {
        match Recording::load(path) {
            Ok(r) => {
                self.recording = r;
                self.file_path = path.display().to_string();
                self.selected = None;
                self.filter.clear();
                self.output.clear();
                self.fit();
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
        if !Path::new(&self.cwd).is_dir() {
            self.status = "Working directory does not exist.".into();
            return;
        }
        self.recording = Recording::new(self.command.clone(), self.cwd.clone(), "strace".into());
        self.capture = Some(StraceBackend.start(args, PathBuf::from(&self.cwd)));
        self.selected = None;
        self.output.clear();
        self.follow = true;
        self.fit();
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
        if self.capture.is_some() && self.follow {
            self.fit();
        }
        if finished {
            self.capture = None;
        }
    }
    fn zoom(&mut self, factor: f64, anchor: f64) {
        let old = self.span_ns;
        self.span_ns = (old * factor).clamp(1_000., 1e16);
        self.start_ns = (self.start_ns + (old - self.span_ns) * anchor).max(0.);
        self.follow = false;
    }
    fn ruler(&self, ui: &mut egui::Ui) {
        let width = ui.available_width().max(100.);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 30.), Sense::hover());
        let label = 155.;
        let timeline = Rect::from_min_max(Pos2::new(rect.left() + label, rect.top()), rect.max);
        let painter = ui.painter();
        painter.text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            "PROCESS / PID",
            FontId::proportional(11.),
            ui.visuals().weak_text_color(),
        );
        let step = tick_step(self.span_ns / 7.);
        let first = (self.start_ns / step).ceil() * step;
        for n in 0..12 {
            let t = first + step * n as f64;
            let x =
                timeline.left() + ((t - self.start_ns) / self.span_ns) as f32 * timeline.width();
            if x > timeline.right() {
                break;
            }
            painter.line_segment(
                [
                    Pos2::new(x, rect.bottom() - 7.),
                    Pos2::new(x, rect.bottom()),
                ],
                Stroke::new(1_f32, ui.visuals().weak_text_color()),
            );
            painter.text(
                Pos2::new(x + 3., rect.top() + 5.),
                Align2::LEFT_TOP,
                format_time(t),
                FontId::monospace(10.),
                ui.visuals().text_color(),
            );
        }
    }
    fn timeline(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("Fit").clicked() {
                self.fit();
            }
            if ui.button("−").clicked() {
                self.zoom(2., 0.5);
            }
            if ui.button("+").clicked() {
                self.zoom(0.5, 0.5);
            }
            ui.checkbox(&mut self.follow, "Follow live");
            ui.separator();
            ui.label("Filter");
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("name, PID, arguments")
                    .desired_width(160.),
            );
            ui.checkbox(&mut self.show_threads, "Threads");
        });
        self.ruler(ui);
        let query = self.filter.to_lowercase();
        let mut ids: Vec<u64> = self
            .recording
            .processes
            .values()
            .filter(|p| {
                (self.show_threads || !p.is_thread)
                    && (query.is_empty()
                        || p.name().to_lowercase().contains(&query)
                        || p.pid.to_string().contains(&query)
                        || p.executions
                            .iter()
                            .any(|e| e.arguments.to_lowercase().contains(&query)))
            })
            .map(|p| p.id)
            .collect();
        ids.sort_by_key(|id| (self.recording.processes[id].start_ns, *id));
        let mut selection = self.selected;
        let mut pan = 0.;
        let mut zoom = None;
        let start = self.start_ns;
        let span = self.span_ns;
        let end = self.recording.duration_ns;
        let label = 155.;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, 26., ids.len(), |ui, range| {
                for index in range {
                    let p = &self.recording.processes[&ids[index]];
                    let (rect, response) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width().max(100.), 26.),
                        Sense::click_and_drag(),
                    );
                    let painter = ui.painter_at(rect);
                    if selection == Some(p.id) {
                        painter.rect_filled(rect, 2., ui.visuals().selection.bg_fill);
                    } else if index % 2 == 0 {
                        painter.rect_filled(rect, 0., ui.visuals().faint_bg_color);
                    }
                    let mut depth = 0;
                    let mut parent = p.parent;
                    while let Some(id) = parent {
                        depth += 1;
                        if depth >= 5 {
                            break;
                        }
                        parent = self.recording.processes.get(&id).and_then(|p| p.parent);
                    }
                    let left = rect.left() + 5. + depth as f32 * 9.;
                    let text = format!("{}  {}", p.name(), p.pid);
                    painter
                        .with_clip_rect(Rect::from_min_max(
                            rect.min,
                            Pos2::new(rect.left() + label - 3., rect.bottom()),
                        ))
                        .text(
                            Pos2::new(left, rect.center().y),
                            Align2::LEFT_CENTER,
                            text,
                            FontId::proportional(12.),
                            ui.visuals().text_color(),
                        );
                    let tr =
                        Rect::from_min_max(Pos2::new(rect.left() + label, rect.top()), rect.max);
                    let tp = painter.with_clip_rect(tr);
                    let step = tick_step(span / 7.);
                    let first = (start / step).ceil() * step;
                    for n in 0..12 {
                        let x = tr.left()
                            + ((first + step * n as f64 - start) / span) as f32 * tr.width();
                        if x > tr.right() {
                            break;
                        }
                        tp.line_segment(
                            [Pos2::new(x, tr.top()), Pos2::new(x, tr.bottom())],
                            Stroke::new(
                                0.5_f32,
                                ui.visuals().weak_text_color().gamma_multiply(0.22),
                            ),
                        );
                    }
                    let x0 = tr.left() + ((p.start_ns as f64 - start) / span) as f32 * tr.width();
                    let x1 = tr.left()
                        + ((p.end_ns.unwrap_or(end) as f64 - start) / span) as f32 * tr.width();
                    if x1 >= tr.left() && x0 <= tr.right() {
                        let color = match p.exit.as_deref() {
                            Some("0") => Color32::from_rgb(58, 154, 141),
                            Some(_) => Color32::from_rgb(203, 100, 90),
                            None => Color32::from_rgb(89, 140, 216),
                        };
                        let bar = Rect::from_min_max(
                            Pos2::new(x0.max(tr.left()), rect.top() + 5.),
                            Pos2::new(x1.max(x0 + 2.).min(tr.right()), rect.bottom() - 5.),
                        );
                        tp.rect_filled(bar, 3., color);
                    }
                    if response.clicked() {
                        selection = Some(p.id);
                    }
                    if response.dragged() {
                        pan -= ui.input(|i| i.pointer.delta().x) as f64 / tr.width().max(1.) as f64
                            * span;
                    }
                    if response.hovered() {
                        let delta = ui.input(|i| {
                            if i.modifiers.ctrl {
                                i.smooth_scroll_delta.y
                            } else {
                                0.
                            }
                        });
                        if delta.abs() > 0. {
                            let a = ui
                                .input(|i| i.pointer.hover_pos())
                                .map(|pos| ((pos.x - tr.left()) / tr.width()).clamp(0., 1.) as f64)
                                .unwrap_or(0.5);
                            zoom = Some(((-delta as f64 * 0.006).exp(), a));
                        }
                        response.on_hover_text(format!(
                            "{} · PID {}\n{}",
                            p.name(),
                            p.pid,
                            format_time(p.duration(end) as f64)
                        ));
                    }
                }
            });
        self.selected = selection;
        if pan != 0. {
            self.start_ns = (self.start_ns + pan).max(0.);
            self.follow = false;
        }
        if let Some((f, a)) = zoom {
            self.zoom(f, a);
        }
        if ids.is_empty() {
            ui.label("No matching processes. Start a recording or change the filter.");
        }
    }
    fn inspector(&mut self, ui: &mut egui::Ui) {
        ui.heading("Process inspector");
        let Some(p) = self
            .selected
            .and_then(|id| self.recording.processes.get(&id))
        else {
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
                            format_time(p.duration(self.recording.duration_ns) as f64),
                        ),
                        ("Exit", p.exit.clone().unwrap_or("running / unknown".into())),
                        (
                            "Parent",
                            p.parent
                                .and_then(|id| self.recording.processes.get(&id))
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
            ui.checkbox(
                &mut self.show_files,
                format!("File operations ({})", p.files.len()),
            );
            if self.show_files {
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
}
fn tick_step(ideal: f64) -> f64 {
    let power = 10f64.powf(ideal.max(1.).log10().floor());
    let ratio = ideal / power;
    power
        * if ratio <= 1. {
            1.
        } else if ratio <= 2. {
            2.
        } else if ratio <= 5. {
            5.
        } else {
            10.
        }
}
fn format_time(ns: f64) -> String {
    if ns >= 1e9 {
        format!("{:.3} s", ns / 1e9)
    } else if ns >= 1e6 {
        format!("{:.2} ms", ns / 1e6)
    } else if ns >= 1e3 {
        format!("{:.1} µs", ns / 1e3)
    } else {
        format!("{:.0} ns", ns)
    }
}
impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("top").resizable(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Fork All");
                ui.weak("BUILD PROFILER");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(&self.status);
                });
            });
            ui.add_space(6.);
            ui.horizontal(|ui| {
                ui.label("Command");
                ui.add_enabled(
                    self.capture.is_none(),
                    egui::TextEdit::singleline(&mut self.command).desired_width(400.),
                );
                if ui
                    .add_enabled(self.capture.is_none(), egui::Button::new("▶ Record"))
                    .clicked()
                {
                    match shell_words::split(&self.command) {
                        Ok(args) => self.start(args),
                        Err(e) => self.status = e.to_string(),
                    }
                }
                if ui
                    .add_enabled(self.capture.is_some(), egui::Button::new("■ Stop"))
                    .clicked()
                {
                    if let Some(c) = &self.capture {
                        c.stop();
                        self.status = "Stopping…".into();
                    }
                }
                if ui
                    .add_enabled(self.capture.is_none(), egui::Button::new("Demo"))
                    .clicked()
                {
                    self.recording = Recording::demo();
                    self.status = "Synthetic demo".into();
                    self.selected = Some(2);
                    self.fit();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Directory");
                ui.add_enabled(
                    self.capture.is_none(),
                    egui::TextEdit::singleline(&mut self.cwd).desired_width(300.),
                );
                ui.label("Recording");
                ui.add(egui::TextEdit::singleline(&mut self.file_path).desired_width(200.));
                if ui
                    .add_enabled(self.capture.is_none(), egui::Button::new("Save"))
                    .clicked()
                {
                    self.save_recording();
                }
                if ui
                    .add_enabled(self.capture.is_none(), egui::Button::new("Open"))
                    .clicked()
                {
                    if let Some(path) = self
                        .recording_dialog()
                        .set_title("Open recording")
                        .pick_file()
                    {
                        self.open_recording(&path);
                    }
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.strong(format_time(self.recording.duration_ns as f64));
                ui.separator();
                ui.label(format!("{} tasks", self.recording.processes.len()));
                ui.separator();
                ui.label(format!(
                    "{} file events",
                    self.recording
                        .processes
                        .values()
                        .map(|p| p.files.len())
                        .sum::<usize>()
                ));
                ui.separator();
                ui.weak(format!("Backend: {}", self.recording.backend));
                ui.checkbox(&mut self.show_output, "Output / diagnostics");
            });
        });
        if self.show_output {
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
                            ui.monospace(&self.output);
                        });
                });
        }
        egui::Panel::right("inspector")
            .resizable(true)
            .default_size(315.)
            .min_size(220.)
            .show(ui, |ui| self.inspector(ui));
        egui::CentralPanel::default().show(ui, |ui| self.timeline(ui));
    }
}
fn headless(args: &[String]) -> i32 {
    // Capture the same event stream without constructing a window.
    if args.len() < 4 || args[0] != "-o" || args[2] != "--" {
        eprintln!("Usage: fall capture -o recording.fall -- command [args...]");
        return 2;
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let command = args[3..].to_vec();
    let mut recording = Recording::new(
        shell_words::join(command.iter().map(String::as_str)),
        cwd.display().to_string(),
        "strace".into(),
    );
    let capture = StraceBackend.start(command, cwd);
    let mut success = false;
    while let Ok(message) = capture.messages.recv() {
        match message {
            Message::Events(events) => {
                for event in events {
                    recording.apply(event);
                }
            }
            Message::Output(line) => eprint!("{line}"),
            Message::Finished {
                success: ok,
                diagnostics,
            } => {
                success = ok;
                recording.complete = ok;
                recording.diagnostics = diagnostics;
                break;
            }
        }
    }
    for note in &recording.diagnostics {
        eprintln!("{note}");
    }
    if let Err(err) = recording.save(Path::new(&args[1])) {
        eprintln!("Save failed: {err}");
        return 2;
    }
    eprintln!("Saved {} tasks to {}", recording.processes.len(), args[1]);
    if success { 0 } else { 1 }
}
fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("install-desktop") {
        match desktop::install() {
            Ok(()) => return Ok(()),
            Err(err) => {
                eprintln!("Desktop installation failed: {err}");
                std::process::exit(1);
            }
        }
    }
    if args.first().map(String::as_str) == Some("capture") {
        std::process::exit(headless(&args[1..]));
    }
    if matches!(args.first().map(String::as_str), Some("-h" | "--help")) {
        println!(
            "fall [record -- COMMAND... | open FILE | capture -o FILE -- COMMAND... | install-desktop]"
        );
        return Ok(());
    }
    let mut app = App::new();
    if args.first().map(String::as_str) == Some("record") {
        let command = args[1..]
            .strip_prefix(&["--".to_owned()])
            .unwrap_or(&args[1..])
            .to_vec();
        app.command = shell_words::join(command.iter().map(String::as_str));
        app.start(command);
    } else if args.first().map(String::as_str) == Some("open") {
        if let Some(path) = args.get(1) {
            app.open_recording(Path::new(path));
        }
    }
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
            cc.egui_ctx.set_theme(egui::ThemePreference::System);
            Ok(Box::new(app))
        }),
    )
}
