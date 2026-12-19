use crate::{format::format_time, model::TimelineState};
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Sense, Stroke};
use fork_all_core::model::{MemoryRecording, MemorySample};

pub fn show(
    ui: &mut egui::Ui,
    state: &mut TimelineState,
    memory: &MemoryRecording,
    label_width: f32,
) {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(100.), 90.),
        Sense::click_and_drag(),
    );
    let plot = Rect::from_min_max(
        Pos2::new(rect.left() + label_width, rect.top() + 8.),
        Pos2::new(rect.right(), rect.bottom() - 8.),
    );
    if response.dragged() {
        state.start_ns = (state.start_ns
            - response.drag_motion().x as f64 / plot.width().max(1.) as f64 * state.span_ns)
            .max(0.);
        state.follow = false;
    }

    let painter = ui.painter();
    painter.text(
        rect.left_top() + egui::vec2(0., 14.),
        Align2::LEFT_TOP,
        "WORKLOAD MEMORY",
        FontId::proportional(11.),
        ui.visuals().weak_text_color(),
    );
    painter.text(
        rect.left_top() + egui::vec2(0., 36.),
        Align2::LEFT_TOP,
        format!("Peak {}", format_bytes(memory.peak_bytes)),
        FontId::proportional(12.),
        ui.visuals().text_color(),
    );
    painter.rect_filled(plot, 2., ui.visuals().faint_bg_color);

    if memory.samples.is_empty() {
        painter.text(
            plot.center(),
            Align2::CENTER_CENTER,
            "No memory samples",
            FontId::proportional(12.),
            ui.visuals().weak_text_color(),
        );
        return;
    }

    let end_ns = state.start_ns + state.span_ns;
    let first = memory
        .samples
        .partition_point(|s| (s.at_ns as f64) < state.start_ns)
        .saturating_sub(1);
    let last = (memory
        .samples
        .partition_point(|s| (s.at_ns as f64) <= end_ns)
        + 1)
    .min(memory.samples.len());
    let scale = memory.peak_bytes.max(1) as f64;
    let graph = plot.shrink2(egui::vec2(0., 4.));
    let position = |sample: &MemorySample| {
        Pos2::new(
            plot.left()
                + ((sample.at_ns as f64 - state.start_ns) / state.span_ns) as f32 * plot.width(),
            graph.bottom() - (sample.bytes as f64 / scale) as f32 * graph.height(),
        )
    };
    let points: Vec<Pos2> = memory.samples[first..last].iter().map(position).collect();
    let painter = ui.painter_at(plot);
    let stroke = Stroke::new(1.5, ui.visuals().selection.stroke.color);
    if points.len() == 1 {
        painter.circle_filled(points[0], 2., stroke.color);
    } else {
        painter.add(egui::Shape::line(points, stroke));
    }

    if let Some(pointer) = response.hover_pos().filter(|p| plot.contains(*p)) {
        let time = state.start_ns
            + ((pointer.x - plot.left()) / plot.width().max(1.)) as f64 * state.span_ns;
        let index = memory.samples.partition_point(|s| (s.at_ns as f64) < time);
        let index = index.min(memory.samples.len() - 1);
        let previous = index.saturating_sub(1);
        let sample = if (memory.samples[previous].at_ns as f64 - time).abs()
            < (memory.samples[index].at_ns as f64 - time).abs()
        {
            &memory.samples[previous]
        } else {
            &memory.samples[index]
        };
        let point = position(sample);
        painter.vline(
            point.x,
            plot.y_range(),
            Stroke::new(1., ui.visuals().weak_text_color()),
        );
        painter.circle_filled(point, 3., stroke.color);
        response.on_hover_text(format!(
            "{} at {}\nKernel-recorded peak: {}\nWhole workload, including charged cache and kernel memory.\nDrag to pan; Ctrl + scroll to zoom.",
            format_bytes(sample.bytes), format_time(sample.at_ns as f64), format_bytes(memory.peak_bytes),
        ));
    }
}

fn format_bytes(bytes: u64) -> String {
    let (divisor, unit) = if bytes >= 1 << 30 {
        (1u64 << 30, "GiB")
    } else if bytes >= 1 << 20 {
        (1u64 << 20, "MiB")
    } else {
        (1u64 << 10, "KiB")
    };
    format!("{:.1} {unit}", bytes as f64 / divisor as f64)
}
