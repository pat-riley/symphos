//! A scalable front view. All highlights and stick positions use the same sample as routing.
use super::{Control::*, Pad};
use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, Ui, pos2, vec2};

pub(super) fn show(ui: &mut Ui, pad: &Pad) {
    let scale = (ui.available_width() / 312.).clamp(0.35, 1.2);
    let (rect, _) = ui.allocate_exact_size(vec2(312., 162.) * scale, Sense::hover());
    let p = |x, y| rect.min + vec2(x, y) * scale;
    let painter = ui.painter_at(rect);
    let outline = ui.visuals().weak_text_color();
    let accent = ui.visuals().selection.stroke.color;
    let ink = ui.visuals().text_color();
    let stroke = Stroke::new(1.3 * scale, outline);
    let path = [
        [(20., 136.), (24., 102.), (31., 54.), (46., 32.)],
        [(46., 32.), (57., 17.), (72., 17.), (95., 21.)],
        [(95., 21.), (121., 25.), (191., 25.), (217., 21.)],
        [(217., 21.), (240., 17.), (255., 17.), (266., 32.)],
        [(266., 32.), (281., 54.), (288., 102.), (292., 136.)],
        [(292., 136.), (296., 161.), (279., 162.), (265., 147.)],
        [(265., 147.), (247., 127.), (244., 110.), (226., 109.)],
        [(226., 109.), (207., 124.), (192., 123.), (181., 112.)],
        [(181., 112.), (168., 107.), (144., 107.), (131., 112.)],
        [(131., 112.), (120., 123.), (105., 124.), (86., 109.)],
        [(86., 109.), (68., 110.), (65., 127.), (47., 147.)],
        [(47., 147.), (33., 162.), (16., 161.), (20., 136.)],
    ];
    for points in path {
        painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
            points.map(|(x, y)| p(x, y)),
            false,
            Color32::TRANSPARENT,
            stroke,
        ));
    }
    let fill = |v: f32| {
        ui.visuals()
            .extreme_bg_color
            .lerp_to_gamma(accent, v.clamp(0., 1.))
    };
    let box_button = |x, y, w, h, key, text: &str| {
        let r = Rect::from_center_size(p(x, y), vec2(w, h) * scale);
        painter.rect(
            r,
            4.,
            fill(pad.value(key)),
            stroke,
            egui::StrokeKind::Inside,
        );
        painter.text(
            r.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(9. * scale),
            ink,
        );
    };
    for (x, a, b, side) in [(71., L1, L2, "L"), (241., R1, R2, "R")] {
        box_button(x, 9., 34., 14., b, &format!("{side}2"));
        box_button(x, 23., 40., 12., a, &format!("{side}1"));
    }
    box_button(156., 48., 77., 32., Touchpad, "");
    box_button(103., 42., 10., 13., Create, "");
    box_button(209., 42., 10., 13., Options, "");
    box_button(156., 87., 19., 16., Home, "PS");
    for (key, x, y, label) in [
        (Up, 71., 51., "▴"),
        (Down, 71., 79., "▾"),
        (Left, 57., 65., "◂"),
        (Right, 85., 65., "▸"),
    ] {
        box_button(x, y, 13., 13., key, label);
    }
    for (key, x, y) in [
        (Triangle, 241., 47.),
        (Square, 223., 65.),
        (Circle, 259., 65.),
        (Cross, 241., 83.),
    ] {
        let c = p(x, y);
        painter.circle(c, 7.5 * scale, fill(pad.value(key)), stroke);
        let s = Stroke::new(scale, ink);
        let point = |dx, dy| c + vec2(dx, dy) * scale;
        match key {
            Triangle => {
                painter.add(egui::Shape::closed_line(
                    vec![point(0., -3.8), point(3.8, 3.), point(-3.8, 3.)],
                    s,
                ));
            }
            Square => {
                painter.rect_stroke(
                    Rect::from_center_size(c, vec2(6., 6.) * scale),
                    0.,
                    s,
                    egui::StrokeKind::Middle,
                );
            }
            Circle => {
                painter.circle_stroke(c, 3.5 * scale, s);
            }
            _ => {
                painter.line_segment([point(-3., -3.), point(3., 3.)], s);
                painter.line_segment([point(-3., 3.), point(3., -3.)], s);
            }
        }
    }
    for (x, axis, press) in [(110., 0, L3), (202., 2, R3)] {
        let c = p(x, 95.);
        painter.circle_stroke(c, 18. * scale, stroke);
        let raw = vec2(pad.axes[axis], -pad.axes[axis + 1]);
        let delta = raw / raw.length().max(1.);
        let tip = c + delta * (9. * scale);
        painter.circle(
            tip,
            9. * scale,
            fill(pad.value(press)),
            Stroke::new(
                1.5 * scale,
                if delta.length() > 0.14 {
                    accent
                } else {
                    outline
                },
            ),
        );
        painter.circle_filled(pos2(tip.x, tip.y), 1.6 * scale, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stick_marker_and_face_button_follow_the_same_sample() {
        let ctx = egui::Context::default();
        let render = |pad: &Pad| {
            let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| show(ui, pad));
            frame.textures_delta.clear();
            frame
                .shapes
                .into_iter()
                .filter_map(|s| match s.shape {
                    egui::Shape::Circle(circle) => Some(circle),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let neutral = render(&Pad::EMPTY);
        let mut active = Pad::EMPTY;
        active.axes[0] = 1.0;
        active.axes[3] = 1.0;
        active.buttons[0] = 1.0;
        let moved = render(&active);
        assert_eq!(neutral.len(), moved.len());
        assert!(
            neutral
                .iter()
                .zip(&moved)
                .any(|(a, b)| b.center.x > a.center.x + 5.0)
        );
        assert!(
            neutral
                .iter()
                .zip(&moved)
                .any(|(a, b)| b.center.y < a.center.y - 5.0)
        );
        assert!(
            neutral
                .iter()
                .zip(&moved)
                .any(|(a, b)| a.center == b.center && a.fill != b.fill)
        );
    }
}
