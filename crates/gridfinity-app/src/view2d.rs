//! Top-down drawings: the drawer layout and the print plates.

use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};
use gridfinity_core::plan::{Plan, Plate};

pub const PIECE_COLOURS: [Color32; 8] = [
    Color32::from_rgb(0x4f, 0x8f, 0x7a),
    Color32::from_rgb(0x5f, 0x8f, 0xc8),
    Color32::from_rgb(0xd0, 0x9a, 0x4f),
    Color32::from_rgb(0xa0, 0x70, 0xc0),
    Color32::from_rgb(0xc0, 0x60, 0x6a),
    Color32::from_rgb(0x7a, 0xa8, 0x4f),
    Color32::from_rgb(0x4f, 0xa8, 0xa8),
    Color32::from_rgb(0xb0, 0x8a, 0x60),
];
pub const BIN_COLOUR: Color32 = Color32::from_rgb(0xe8, 0xb0, 0x4a);

pub fn piece_colour(i: usize) -> Color32 {
    PIECE_COLOURS[i % PIECE_COLOURS.len()]
}

/// Maps mm (y up, origin front-left) into a screen rect, keeping aspect ratio.
struct Mapper {
    origin: Pos2,
    scale: f32,
    h_mm: f32,
}

impl Mapper {
    fn new(area: Rect, w_mm: f32, h_mm: f32) -> Self {
        let scale = (area.width() / w_mm).min(area.height() / h_mm);
        let size = Vec2::new(w_mm, h_mm) * scale;
        let origin = area.center() - size / 2.0;
        Mapper { origin, scale, h_mm }
    }
    fn pt(&self, x: f32, y: f32) -> Pos2 {
        self.origin + Vec2::new(x * self.scale, (self.h_mm - y) * self.scale)
    }
    fn rect(&self, x: f32, y: f32, w: f32, d: f32) -> Rect {
        Rect::from_two_pos(self.pt(x, y), self.pt(x + w, y + d))
    }
}

fn hatch(painter: &egui::Painter, r: Rect, colour: Color32) {
    painter.rect_filled(r, 0.0, colour.gamma_multiply(0.35));
    let step = 7.0;
    let mut t = -r.height();
    let p = painter.with_clip_rect(r);
    while t < r.width() {
        p.line_segment(
            [Pos2::new(r.left() + t, r.bottom()), Pos2::new(r.left() + t + r.height(), r.top())],
            Stroke::new(1.0, colour.gamma_multiply(0.6)),
        );
        t += step;
    }
}

/// The drawer seen from above, with grid cells, padding and piece outlines.
pub fn drawer_layout(ui: &mut Ui, plan: &Plan, drawer: (f64, f64), height: f32) {
    let (dw, dd) = (drawer.0 as f32, drawer.1 as f32);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let p = ui.painter_at(rect);
    let text = ui.visuals().text_color();
    let weak = ui.visuals().weak_text_color();
    let area = rect.shrink2(Vec2::new(30.0, 28.0));
    let m = Mapper::new(area, dw.max(1.0), dd.max(1.0));

    let drawer_rect = m.rect(0.0, 0.0, dw, dd);
    p.rect_filled(drawer_rect, 2.0, ui.visuals().extreme_bg_color);
    dashed_rect(&p, drawer_rect, Stroke::new(1.0, weak));
    p.text(drawer_rect.center_top() - Vec2::new(0.0, 6.0), Align2::CENTER_BOTTOM, format!("Drawer {} mm", dw), FontId::proportional(13.0), weak);
    p.text(drawer_rect.center_bottom() + Vec2::new(0.0, 6.0), Align2::CENTER_TOP, format!("front · {} mm deep", dd), FontId::proportional(12.0), weak);

    let (ox, oy) = (plan.offset.0 as f32, plan.offset.1 as f32);
    for (pi, pc) in plan.layout.pieces.iter().enumerate() {
        let c = piece_colour(pi);
        let mut y = oy + pc.y as f32;
        for row in &pc.rows {
            let mut x = ox + pc.x as f32;
            for col in &pc.cols {
                let r = m.rect(x, y, col.size as f32, row.size as f32);
                if row.is_pad() || col.is_pad() {
                    hatch(&p, r, weak);
                } else {
                    let inset = (2.5 * m.scale).min(r.width() * 0.2);
                    p.rect_filled(r.shrink(inset), CornerRadius::same((3.0 * m.scale).min(8.0) as u8), c.gamma_multiply(0.3));
                }
                x += col.size as f32;
            }
            y += row.size as f32;
        }
        let r = m.rect(ox + pc.x as f32, oy + pc.y as f32, pc.w as f32, pc.d as f32);
        p.rect_stroke(r, 0.0, Stroke::new(2.5, c), StrokeKind::Inside);
        p.text(r.center() - Vec2::new(0.0, 2.0), Align2::CENTER_BOTTOM, &pc.label, FontId::proportional(22.0), c);
        p.text(r.center() + Vec2::new(0.0, 2.0), Align2::CENTER_TOP, format!("{:.1} × {:.1}", pc.w, pc.d), FontId::proportional(12.0), text);
    }
}

fn dashed_rect(p: &egui::Painter, r: Rect, s: Stroke) {
    let pts = vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    p.extend(Shape::dashed_line(&pts, s, 6.0, 4.0));
}

/// One print plate seen from above.
pub fn plate(ui: &mut Ui, plan: &Plan, plate: &Plate, size: f32) {
    let (bw, bd) = (plan.bed.0 as f32, plan.bed.1 as f32);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(size, size * bd / bw), Sense::hover());
    let p = ui.painter_at(rect);
    let m = Mapper::new(rect.shrink(2.0), bw, bd);
    p.rect(m.rect(0.0, 0.0, bw, bd), 4.0, ui.visuals().extreme_bg_color, Stroke::new(1.0, ui.visuals().weak_text_color()), StrokeKind::Inside);
    for it in &plate.items {
        let r = m.rect(it.x as f32, it.y as f32, it.fw as f32, it.fd as f32);
        let fill = if it.data.is_bin {
            BIN_COLOUR
        } else {
            piece_colour(plan.layout.pieces.iter().position(|p| p.label == it.data.label).unwrap_or(0))
        };
        p.rect(r, 3.0, fill.gamma_multiply(0.85), Stroke::new(0.6, Color32::from_gray(40)), StrokeKind::Inside);
        let label = if it.data.is_bin {
            it.data.label.trim_start_matches("Bin ").split(' ').next().unwrap_or("").to_string()
        } else {
            it.data.label.clone()
        };
        let fs = (r.width() / 4.0).clamp(7.0, 14.0);
        p.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(fs), Color32::from_gray(20));
    }
}
