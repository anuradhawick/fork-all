use crate::{format::format_time, icons};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use fork_all_core::model::{Process, Recording};

const PROCESS_LABEL_WIDTH: f32 = 155.;

const FILTER_TOOLTIP: &str = concat!(
    "Filter process rows by executable name, PID, or captured arguments. ",
    "Clear to show all matching tasks.",
);
const FOLLOW_TOOLTIP: &str = concat!(
    "Keep the whole recording in view as events arrive. ",
    "Panning or zooming turns this off.",
);
const FIT_TOOLTIP: &str = "Fit the entire recording into the timeline.";
const ZOOM_OUT_TOOLTIP: &str = "Zoom out to show more time. Also available with Ctrl + scroll.";
const ZOOM_IN_TOOLTIP: &str = "Zoom in to see more detail. Also available with Ctrl + scroll.";
const CLEAR_TOOLTIP: &str = "Clear the filter.";
const CHILDREN_TOOLTIP: &str = "Include captured children of the filtered PID.";
const CHILDREN_DISABLED_TOOLTIP: &str = "Enter a numeric PID to enable this option.";
const THREADS_TOOLTIP: &str = "Include captured threads alongside processes in the timeline.";
const ROW_TOOLTIP: &str = concat!(
    "Click to inspect · drag or Shift + scroll to pan\n",
    "Ctrl + scroll to zoom",
);

pub struct Timeline {
    pub follow: bool,
    filter: String,
    show_threads: bool,
    show_children: bool,
    start_ns: f64,
    span_ns: f64,
}

impl Default for Timeline {
    fn default() -> Self {
        Self {
            follow: true,
            filter: String::new(),
            show_threads: false,
            show_children: false,
            start_ns: 0.,
            span_ns: 7e9,
        }
    }
}

impl Timeline {
    pub fn clear_filter(&mut self) {
        self.filter.clear();
    }

    pub fn fit(&mut self, duration_ns: u64) {
        self.start_ns = 0.;
        self.span_ns = (duration_ns as f64 * 1.025).max(1e6);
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
        let label = PROCESS_LABEL_WIDTH;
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

    pub fn show(&mut self, ui: &mut egui::Ui, recording: &Recording, selected: &mut Option<u64>) {
        self.show_controls(ui, recording);
        self.ruler(ui);
        let ids = self.visible_ids(recording);
        self.handle_scroll(ui);

        let mut rows = TimelineRows {
            recording,
            selected: *selected,
            filter_pid: None,
            pan: 0.,
            start: self.start_ns,
            span: self.span_ns,
        };
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, 26., ids.len(), |ui, range| {
                for index in range {
                    rows.show_row(ui, index, ids[index]);
                }
            });
        *selected = rows.selected;
        if let Some(pid) = rows.filter_pid {
            self.filter = pid.to_string();
        }
        if rows.pan != 0. {
            self.start_ns = (self.start_ns + rows.pan).max(0.);
            self.follow = false;
        }
        if ids.is_empty() {
            ui.label("No matching processes. Start a recording or change the filter.");
        }
    }

    fn show_controls(&mut self, ui: &mut egui::Ui, recording: &Recording) {
        ui.horizontal(|ui| {
            if icons::button(ui, true, icons::FIT, "Fit timeline", FIT_TOOLTIP).clicked() {
                self.fit(recording.duration_ns);
            }
            if icons::button(ui, true, icons::ZOOM_OUT, "Zoom out", ZOOM_OUT_TOOLTIP).clicked() {
                self.zoom(2., 0.5);
            }
            if icons::button(ui, true, icons::ZOOM_IN, "Zoom in", ZOOM_IN_TOOLTIP).clicked() {
                self.zoom(0.5, 0.5);
            }
            ui.checkbox(&mut self.follow, "Follow live")
                .on_hover_text(FOLLOW_TOOLTIP);
            ui.separator();
            ui.label("Filter");
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("name, PID, arguments")
                    .desired_width(160.)
                    .align(egui::Align2::LEFT_CENTER)
                    .margin(egui::Margin::symmetric(4, 6))
                    .min_size(egui::vec2(0., icons::BUTTON_HEIGHT)),
            )
            .on_hover_text(FILTER_TOOLTIP);

            if !self.filter.is_empty()
                && icons::button(ui, true, icons::CLEAR, "Clear filter", CLEAR_TOOLTIP).clicked()
            {
                self.filter.clear();
            }

            let pid_filter = self.filter.trim().parse::<u32>().ok();

            if pid_filter.is_none() {
                self.show_children = false;
            }
            ui.add_enabled(
                pid_filter.is_some(),
                egui::Checkbox::new(&mut self.show_children, "Children"),
            )
            .on_hover_text(CHILDREN_TOOLTIP)
            .on_disabled_hover_text(CHILDREN_DISABLED_TOOLTIP);
            ui.checkbox(&mut self.show_threads, "Threads")
                .on_hover_text(THREADS_TOOLTIP);
        });
    }

    fn visible_ids(&self, recording: &Recording) -> Vec<u64> {
        let query = self.filter.to_lowercase();
        let pid_filter = self.filter.trim().parse::<u32>().ok();
        let mut ids: Vec<u64> = recording
            .processes
            .values()
            .filter(|p| {
                if let Some(pid) = pid_filter {
                    return (self.show_threads || !p.is_thread)
                        && (p.pid == pid
                            || (self.show_children && Self::is_descendant(p, pid, recording)));
                }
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
        ids.sort_by_key(|id| (recording.processes[id].start_ns, *id));
        ids
    }

    fn handle_scroll(&mut self, ui: &mut egui::Ui) {
        let label = PROCESS_LABEL_WIDTH;
        let viewport = ui.available_rect_before_wrap();
        if ui.rect_contains_pointer(viewport) {
            let (horizontal, zoom, pointer) = ui.input(|input| {
                (
                    input.smooth_scroll_delta().x,
                    input.zoom_delta(),
                    input.pointer.hover_pos(),
                )
            });
            let timeline_width = (viewport.width() - label).max(1.);

            if horizontal != 0. {
                self.start_ns = (self.start_ns
                    - horizontal as f64 / timeline_width as f64 * self.span_ns)
                    .max(0.);
                self.follow = false;
                // Keep the vertical scroll area from treating horizontal scrolling as vertical.
                ui.input_mut(|input| input.smooth_scroll_delta.x = 0.);
            }

            if zoom != 1. {
                let anchor = pointer
                    .map(|pos| ((pos.x - viewport.left() - label) / timeline_width).clamp(0., 1.))
                    .unwrap_or(0.5);
                self.zoom(1. / zoom as f64, anchor as f64);
            }
        }
    }

    fn is_descendant(
        process: &fork_all_core::model::Process,
        pid: u32,
        recording: &Recording,
    ) -> bool {
        let mut parent = process.parent;

        while let Some(id) = parent {
            let Some(p) = recording.processes.get(&id) else {
                return false;
            };

            if p.pid == pid {
                return true;
            }

            parent = p.parent;
        }

        false
    }
}

struct TimelineRows<'a> {
    recording: &'a Recording,
    selected: Option<u64>,
    filter_pid: Option<u32>,
    pan: f64,
    start: f64,
    span: f64,
}

impl TimelineRows<'_> {
    fn show_row(&mut self, ui: &mut egui::Ui, index: usize, id: u64) {
        let p = &self.recording.processes[&id];
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(ui.available_width().max(100.), 26.),
            Sense::click_and_drag(),
        );
        self.paint_row(ui, rect, p, index);
        if response.clicked() {
            self.selected = Some(p.id);
        }
        response.context_menu(|ui| {
            if ui.button(format!("Filter by PID: {}", p.pid)).clicked() {
                self.filter_pid = Some(p.pid);
                ui.close();
            }
        });
        if response.dragged_by(egui::PointerButton::Primary) {
            let drag = response.drag_delta();

            self.pan -=
                drag.x as f64 / (rect.width() - PROCESS_LABEL_WIDTH).max(1.) as f64 * self.span;

            ui.scroll_with_delta_animation(
                egui::vec2(0., drag.y),
                egui::style::ScrollAnimation::none(),
            );
        }
        if response.hovered() {
            response.on_hover_text(format!(
                "{} · PID {}\n{}\n{}",
                p.name(),
                p.pid,
                format_time(p.duration(self.recording.duration_ns) as f64),
                ROW_TOOLTIP,
            ));
        }
    }

    fn paint_row(&self, ui: &egui::Ui, rect: Rect, p: &Process, index: usize) {
        let painter = ui.painter_at(rect);
        if self.selected == Some(p.id) {
            painter.rect_filled(rect, 2., ui.visuals().selection.bg_fill);
        } else if index.is_multiple_of(2) {
            painter.rect_filled(rect, 0., ui.visuals().faint_bg_color);
        }
        self.paint_name(ui, rect, p);
        let track = Rect::from_min_max(
            Pos2::new(rect.left() + PROCESS_LABEL_WIDTH, rect.top()),
            rect.max,
        );
        self.paint_grid(ui, track);
        self.paint_bar(ui, track, p);
    }

    fn paint_name(&self, ui: &egui::Ui, rect: Rect, p: &Process) {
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
        ui.painter_at(rect)
            .with_clip_rect(Rect::from_min_max(
                rect.min,
                Pos2::new(rect.left() + PROCESS_LABEL_WIDTH - 3., rect.bottom()),
            ))
            .text(
                Pos2::new(left, rect.center().y),
                Align2::LEFT_CENTER,
                text,
                FontId::proportional(12.),
                ui.visuals().text_color(),
            );
    }

    fn paint_grid(&self, ui: &egui::Ui, tr: Rect) {
        let tp = ui.painter_at(tr);
        let step = tick_step(self.span / 7.);
        let first = (self.start / step).ceil() * step;
        for n in 0..12 {
            let x = tr.left()
                + ((first + step * n as f64 - self.start) / self.span) as f32 * tr.width();
            if x > tr.right() {
                break;
            }
            tp.line_segment(
                [Pos2::new(x, tr.top()), Pos2::new(x, tr.bottom())],
                Stroke::new(0.5_f32, ui.visuals().weak_text_color().gamma_multiply(0.22)),
            );
        }
    }

    fn paint_bar(&self, ui: &egui::Ui, tr: Rect, p: &Process) {
        let end = self.recording.duration_ns;
        let x0 = tr.left() + ((p.start_ns as f64 - self.start) / self.span) as f32 * tr.width();
        let x1 = tr.left()
            + ((p.end_ns.unwrap_or(end) as f64 - self.start) / self.span) as f32 * tr.width();
        if x1 >= tr.left() && x0 <= tr.right() {
            let color = match p.exit.as_deref() {
                Some("0") => Color32::from_rgb(58, 154, 141),
                Some(_) => Color32::from_rgb(203, 100, 90),
                None => Color32::from_rgb(89, 140, 216),
            };
            let bar = Rect::from_min_max(
                Pos2::new(x0.max(tr.left()), tr.top() + 5.),
                Pos2::new(x1.max(x0 + 2.).min(tr.right()), tr.bottom() - 5.),
            );
            ui.painter_at(tr).rect_filled(bar, 3., color);
        }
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
