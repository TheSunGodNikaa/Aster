//! Procedural aster. Each petal is a folded strip with two differently lit faces.
use super::*;
use egui::{Color32, Painter, Pos2};
use std::f32::consts::{PI, TAU};

fn petal(
    mesh: &mut egui::Mesh,
    origin: Pos2,
    angle: f32,
    length: f32,
    width: f32,
    base: Color32,
    tip: Color32,
) {
    let axis = Vec2::angled(angle);
    let normal = axis.rot90();
    for i in 0..=16 {
        let t = i as f32 / 16.;
        let bow = (PI * t).sin().max(0.);
        let span = width * bow.sqrt() * (0.48 + 0.68 * t);
        let center = origin + axis * (length * t) + normal * (bow * width * 0.86);
        let tone = theme::lerp_color(base, tip, t);
        let n = mesh.vertices.len() as u32;
        mesh.colored_vertex(center - normal * span, tone);
        mesh.colored_vertex(center, theme::lerp_color(tone, c::ON_PRIMARY, 0.38));
        mesh.colored_vertex(
            center + normal * span,
            theme::lerp_color(tone, c::PRIMARY_DEEP, 0.44),
        );
        if i > 0 {
            for k in [n, n + 1] {
                mesh.add_triangle(k - 3, k - 2, k);
                mesh.add_triangle(k, k - 2, k + 1);
            }
        }
    }
}

// A finite wave of petals opens from the outer edge inwards.
fn bloom(p: &Painter, center: Pos2, radius: f32, phase: f32, angle: f32) {
    let mut mesh = egui::Mesh::default();
    for (layer, (count, scale, base, tip)) in [
        (24, 1., c::PRIMARY_DEEP, c::SECONDARY_CONTAINER),
        (18, 0.80, c::PRIMARY, c::TERTIARY_CONTAINER),
        (12, 0.58, c::PRIMARY_SOFT, c::ON_PRIMARY),
    ]
    .into_iter()
    .enumerate()
    {
        for i in 0..count {
            let f = i as f32 / count as f32;
            let local = ((phase - 0.09 * layer as f32 - 0.18 * f) / 0.64).clamp(0., 1.);
            let open = 1. - (1. - local).powi(3);
            let a = f * TAU + layer as f32 * 0.28 + angle * (1. + layer as f32 * 0.4)
                - (1. - open) * 0.85;
            let length = radius * scale * (0.22 + 0.78 * open);
            petal(
                &mut mesh,
                center,
                a,
                length,
                length * 3.6 / count as f32,
                base,
                tip,
            );
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

// Fine contour lines echo the folds in the flower. Geometry only changes on interaction.
pub(super) fn contours(p: &Painter, r: Rect, phase: f32, ink: Color32) {
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    for i in 0..26 {
        let f = i as f32 / 25.;
        let points = (0..=64)
            .map(|k| {
                let x = k as f32 / 64.;
                let y = 0.52
                    + 0.24 * (TAU * x + phase * 2.4 + f * 2.).sin()
                    + 0.35 * (f - 0.5)
                    + 0.09 * (x * 12. - f * 3.).cos();
                pos2(r.left() + x * r.width(), r.top() + y * r.height())
            })
            .collect();
        p.add(egui::Shape::line(
            points,
            Stroke::new(0.85, ink.gamma_multiply(0.15 + 0.45 * f)),
        ));
    }
}

pub(super) fn mark(p: &Painter, center: Pos2, progress: f32) {
    for i in 0..12 {
        let a = TAU * i as f32 / 12. + progress * PI;
        let v = Vec2::angled(a);
        p.line_segment(
            [center + v * 4., center + v * 14.],
            Stroke::new(
                3.,
                if i % 2 == 0 {
                    c::PRIMARY
                } else {
                    c::PRIMARY_SOFT
                },
            ),
        );
    }
}

pub(super) fn hero(ui: &mut Ui, w: &Wizard) {
    let done = w.d.step == 7;
    let reduced = w.d.prefs.reduced_motion;
    let (rect, response) = ui.allocate_exact_size(
        vec2(
            ui.available_width(),
            if ui.clip_rect().height() < 440. {
                126.
            } else {
                184.
            },
        ),
        Sense::hover(),
    );
    let elapsed = ui.input(|i| i.time) - w.start;
    let phase = if reduced || w.target.is_some() {
        1.
    } else {
        (elapsed as f32 / 0.83).clamp(0., 1.)
    };
    if phase < 1. {
        ui.ctx().request_repaint();
    }
    let hover = if reduced {
        0.
    } else {
        ui.ctx()
            .animate_bool_with_time(response.id, response.hovered(), motion::STATE_CHANGE_SECS)
    };
    let p = ui.painter();
    let center = rect.center();
    let radius = rect.height() * 0.45;
    p.rect_filled(rect, 22., c::ON_PRIMARY_CONTAINER);
    contours(
        p,
        rect.shrink2(vec2(1., 9.)),
        phase + hover * 0.12,
        c::PRIMARY_SOFT,
    );
    for i in (1..=14).rev() {
        p.circle_filled(
            center,
            radius * i as f32 / 13.,
            c::ON_PRIMARY_CONTAINER.gamma_multiply(0.16),
        );
    }
    bloom(p, center, radius * (1. + 0.05 * hover), phase, hover * 0.09);
    for i in 0..16 {
        let angle = TAU * (i as f32 + 0.5) / 16.;
        let dir = Vec2::angled(angle);
        let distance = (1. - (1. - phase).powi(3)) * (0.77 + 0.11 * (i % 3) as f32);
        let at = center + vec2(dir.x * rect.width() * 0.44, dir.y * radius) * distance;
        let size = if i % 3 == 0 { 3.7 } else { 1.6 };
        for axis in [Vec2::X, Vec2::Y] {
            let v = axis * size * phase;
            p.line_segment([at - v, at + v], Stroke::new(1.3, c::TERTIARY_CONTAINER));
        }
    }
    let disk = if done { 24. } else { 12. };
    p.circle_filled(center, disk, c::ON_PRIMARY_CONTAINER);
    if done {
        let t = ((phase - 0.52) / 0.48).clamp(0., 1.);
        let a = center + vec2(-11., 0.);
        let b = center + vec2(-3., 8.);
        let stroke = Stroke::new(3.5, c::ON_PRIMARY);
        p.line_segment([a, a.lerp(b, (t * 3.).min(1.))], stroke);
        if t > 1. / 3. {
            p.line_segment([b, b.lerp(center + vec2(12., -8.), t * 1.5 - 0.5)], stroke);
        }
    } else {
        p.circle_filled(center, 7., c::YELLOW_CONTAINER);
    }
    ui.add_space(16.);
}
