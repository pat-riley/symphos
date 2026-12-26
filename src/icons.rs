use crate::help::HoverHelp;
use eframe::egui::{self, Color32, Rect, Response, Stroke, Vec2};

#[derive(Clone, Copy)]
pub enum Icon {
    Pause,
    Play,
    Waveform,
    Waterfall,
    Sphere,
    Cylinder,
    Rings,
    Rings2,
    Resonance,
    Cathedral,
    Asterion,
    Undertow,
    Tunnel,
    Hologram,
    Aurelia,
    Floraison,
    Plume,
    Caldera,
    Cymatics2,
    Spectrogram,
    Oscilloscope,
    Veroni,
    Strata,
    Flux,
    Inspector,
    Browser,
    Folder,
    Media,
    Plus,
    Export,
    Save,
    GridView,
    ListView,
    Fullscreen,
    Restore,
    Close,
    Stereo,
    Settings,
    Surface,
    Lines,
    YLines,
    Wireframe,
    Dots,
    Stems,
    Bars,
    Palette,
    Eye,
    Mixer,
    Effects,
    Monitor,
    #[cfg(feature = "development")]
    Camera,
    Clock,
    AudioMappings,
    Controller,
    Knob,
    Levels,
    Eyedropper,
}

pub fn sized_button(
    ui: &mut egui::Ui,
    icon: Icon,
    selected: bool,
    size: f32,
    description: &str,
) -> Response {
    let response = ui.add(
        egui::Button::new("")
            .min_size(Vec2::splat(size))
            .selected(selected),
    );
    let color = ui.style().interact(&response).fg_stroke.color;
    paint(ui, response.rect, icon, color);
    response.help_text(description)
}

/// A monochrome, borderless toolbar control matching a native sidebar toggle.
pub fn sidebar_toggle(ui: &mut egui::Ui, open: bool, size: f32, description: &str) -> Response {
    toolbar_toggle(ui, Icon::Inspector, open, size, description)
}

pub fn browser_toggle(ui: &mut egui::Ui, open: bool, size: f32, description: &str) -> Response {
    toolbar_toggle(ui, Icon::Browser, open, size, description)
}

pub(crate) fn toolbar_toggle(
    ui: &mut egui::Ui,
    icon: Icon,
    open: bool,
    size: f32,
    description: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
    if response.hovered() || response.is_pointer_button_down_on() {
        ui.painter()
            .rect_filled(rect, 5.0, ui.visuals().text_color().gamma_multiply(0.08));
    }
    let color = ui
        .style()
        .interact(&response)
        .fg_stroke
        .color
        .gamma_multiply(if open { 1.0 } else { 0.65 });
    paint(ui, rect, icon, color);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .help_text(crate::shortcuts::platform_label(description))
}

/// Larger, high-contrast glyphs for the studio's bottom navigation.
pub(crate) fn paint_dock_icon(ui: &egui::Ui, rect: Rect, icon: Icon, color: Color32) {
    let painter = ui.painter_at(rect);
    let unit = rect.width().min(rect.height()) / 26.0;
    let origin = rect.center() - Vec2::splat(13.0 * unit);
    let p = |x: f32, y: f32| origin + Vec2::new(x, y) * unit;
    let stroke = Stroke::new(1.8 * unit, color);
    let line = |points: &[(f32, f32)]| {
        painter.add(egui::Shape::line(
            points.iter().map(|&(x, y)| p(x, y)).collect(),
            stroke,
        ));
    };
    match icon {
        Icon::Levels => {
            for (x, y) in [(3.0, 14.0), (8.0, 8.0), (13.0, 3.0), (18.0, 10.0)] {
                painter.rect_filled(Rect::from_min_max(p(x, y), p(x + 3.5, 23.0)), 1.2, color);
            }
        }
        Icon::Waveform => {
            let points = (0..=48)
                .map(|i| {
                    let t = i as f32 / 48.0;
                    p(
                        2.0 + 22.0 * t,
                        13.0 - 8.0 * (t * std::f32::consts::TAU).sin(),
                    )
                })
                .collect();
            painter.add(egui::Shape::line(points, stroke));
            painter.circle_filled(p(7.5, 5.0), 2.3 * unit, color);
            painter.circle_filled(p(18.5, 21.0), 2.3 * unit, color);
        }
        Icon::Knob => {
            painter.circle_stroke(p(13.0, 13.0), 10.0 * unit, stroke);
            painter.circle_stroke(p(13.0, 13.0), 6.6 * unit, stroke);
            line(&[(13.0, 13.0), (9.5, 8.0)]);
        }
        Icon::Mixer => {
            for (y, x) in [(5.0, 10.0), (13.0, 17.0), (21.0, 8.0)] {
                line(&[(2.0, y), (24.0, y)]);
                painter.rect_filled(
                    Rect::from_center_size(p(x, y), Vec2::new(4.5, 6.0) * unit),
                    1.0,
                    color,
                );
            }
        }
        Icon::Effects => {
            line(&[(4., 22.), (20., 6.)]);
            line(&[(13., 9.), (17., 13.)]);
            for (x, y, radius) in [(5., 6., 3.), (20., 20., 2.5), (21., 3., 2.)] {
                line(&[(x - radius, y), (x + radius, y)]);
                line(&[(x, y - radius), (x, y + radius)]);
            }
        }
        Icon::Export => {
            line(&[(3.0, 15.0), (3.0, 23.0), (23.0, 23.0), (23.0, 15.0)]);
            line(&[(13.0, 18.0), (13.0, 3.0)]);
            painter.add(egui::Shape::convex_polygon(
                vec![p(6.5, 9.5), p(13.0, 2.0), p(19.5, 9.5)],
                color,
                Stroke::NONE,
            ));
        }
        _ => paint(ui, rect, icon, color),
    }
}

pub fn paint(ui: &egui::Ui, rect: Rect, icon: Icon, color: Color32) {
    paint_glyph(ui, rect, icon, color, 1.);
}

/// Keep browser glyphs compact without shrinking their click targets.
pub(crate) fn browser_icon(ui: &egui::Ui, rect: Rect, icon: Icon, color: Color32) {
    paint_glyph(
        ui,
        Rect::from_center_size(rect.center(), Vec2::splat(15.)),
        icon,
        color,
        0.75,
    );
}

fn paint_glyph(ui: &egui::Ui, rect: Rect, icon: Icon, color: Color32, scale: f32) {
    let painter = ui.painter_at(rect);
    let origin = rect.center() - Vec2::splat(10.0 * scale);
    let p = |x: f32, y: f32| origin + Vec2::new(x, y) * scale;
    let stroke = Stroke::new(1.4 * scale, color);
    let line = |points: &[(f32, f32)]| {
        painter.add(egui::Shape::line(
            points.iter().map(|&(x, y)| p(x, y)).collect(),
            stroke,
        ));
    };
    match icon {
        Icon::Folder => {
            line(&[
                (2., 17.),
                (2., 4.),
                (8., 4.),
                (10., 7.),
                (18., 7.),
                (18., 17.),
                (2., 17.),
            ]);
        }
        Icon::GridView => {
            for (x, y) in [(3.0, 3.0), (11.0, 3.0), (3.0, 11.0), (11.0, 11.0)] {
                painter.rect_stroke(
                    Rect::from_min_size(p(x, y), Vec2::splat(6.0 * scale)),
                    1.0,
                    stroke,
                    egui::StrokeKind::Inside,
                );
            }
        }
        Icon::ListView => {
            for y in [4.0, 10.0, 16.0] {
                painter.circle_filled(p(3.0, y), scale, color);
                line(&[(7.0, y), (18.0, y)]);
            }
        }
        Icon::Export => {
            line(&[(3., 11.), (3., 17.5), (17., 17.5), (17., 11.)]);
            line(&[(10., 12.5), (10., 2.)]);
            line(&[(5.5, 6.5), (10., 2.), (14.5, 6.5)]);
        }
        Icon::Save => {
            line(&[
                (3.0, 2.0),
                (14.0, 2.0),
                (18.0, 6.0),
                (18.0, 18.0),
                (2.0, 18.0),
                (2.0, 2.0),
                (3.0, 2.0),
            ]);
            line(&[(6.0, 2.0), (6.0, 8.0), (13.0, 8.0), (13.0, 2.0)]);
            line(&[(6.0, 18.0), (6.0, 12.0), (14.0, 12.0), (14.0, 18.0)]);
        }
        Icon::Eye => {
            line(&[
                (1., 10.),
                (4., 6.5),
                (7., 5.),
                (10., 4.5),
                (13., 5.),
                (16., 6.5),
                (19., 10.),
                (16., 13.5),
                (13., 15.),
                (10., 15.5),
                (7., 15.),
                (4., 13.5),
                (1., 10.),
            ]);
            painter.circle_filled(p(10., 10.), 3., color);
        }
        Icon::Monitor => {
            painter.rect_stroke(
                Rect::from_min_max(p(1., 3.), p(19., 15.)),
                2.,
                stroke,
                egui::StrokeKind::Inside,
            );
            line(&[(10., 15.), (10., 18.)]);
            line(&[(6., 18.), (14., 18.)]);
        }
        Icon::Mixer => {
            for (x, y) in [(4., 8.), (10., 13.), (16., 6.)] {
                line(&[(x, 2.), (x, 18.)]);
                painter.rect_filled(
                    Rect::from_center_size(p(x, y), Vec2::new(5., 4.)),
                    1.,
                    color,
                );
            }
        }
        Icon::Effects => {
            line(&[(3., 17.), (16., 4.)]);
            line(&[(10., 7.), (13., 10.)]);
            for (x, y) in [(4., 4.), (16., 16.)] {
                line(&[(x - 2., y), (x + 2., y)]);
                line(&[(x, y - 2.), (x, y + 2.)]);
            }
        }
        Icon::Palette => {
            painter.circle_stroke(p(10.0, 10.0), 8.0 * scale, stroke);
            for (x, y) in [(6.0, 5.0), (11.0, 4.0), (15.0, 8.0), (6.0, 11.0)] {
                painter.circle_filled(p(x, y), 1.5 * scale, color);
            }
            painter.circle_stroke(p(12.0, 14.0), 2.0 * scale, stroke);
        }
        #[cfg(feature = "development")]
        Icon::Camera => {
            painter.rect_stroke(
                Rect::from_min_max(p(2.0, 5.0), p(18.0, 17.0)),
                2.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.circle_stroke(p(10.0, 11.0), 3.4, stroke);
            line(&[(5.0, 5.0), (6.0, 2.0), (12.0, 2.0), (14.0, 5.0)]);
        }
        Icon::Clock => {
            painter.circle_stroke(p(10.0, 10.0), 8.0, stroke);
            line(&[(10.0, 4.0), (10.0, 10.0), (14.0, 12.0)]);
        }
        Icon::Controller => {
            line(&[
                (2., 13.),
                (3., 8.),
                (5., 5.),
                (8., 5.),
                (10., 6.),
                (12., 5.),
                (15., 5.),
                (17., 8.),
                (18., 13.),
                (17., 15.),
                (15., 15.),
                (12., 12.),
                (8., 12.),
                (5., 15.),
                (3., 15.),
                (2., 13.),
            ]);
            line(&[(4.5, 9.), (8.5, 9.)]);
            line(&[(6.5, 7.), (6.5, 11.)]);
            painter.circle_filled(p(14., 8.), 1., color);
            painter.circle_filled(p(15.5, 10.), 1., color);
        }
        Icon::Knob => {
            let points = (0..=32)
                .map(|i| {
                    let angle = std::f32::consts::PI * (0.75 + i as f32 / 32.0 * 1.5);
                    p(10.0 + 8.0 * angle.cos(), 10.0 + 8.0 * angle.sin())
                })
                .collect();
            painter.add(egui::Shape::line(points, stroke));
            painter.circle_stroke(p(10.0, 10.0), 5.4, stroke);
            line(&[(10.0, 10.0), (7.0, 6.8)]);
        }
        Icon::Levels => {
            for (x, top) in [(3.0, 9.0), (8.5, 3.0), (14.0, 6.0)] {
                painter.rect_filled(Rect::from_min_max(p(x, top), p(x + 3.0, 17.0)), 0.6, color);
                line(&[(x, top - 2.5), (x + 3.0, top - 2.5)]);
            }
        }
        Icon::Eyedropper => {
            line(&[
                (12.0, 5.0),
                (4.0, 13.0),
                (3.0, 17.0),
                (7.0, 16.0),
                (15.0, 8.0),
            ]);
            line(&[(10.0, 4.0), (16.0, 10.0)]);
            line(&[(13.0, 5.0), (16.0, 2.0), (19.0, 5.0), (16.0, 8.0)]);
        }
        Icon::AudioMappings => {
            line(&[(2.0, 10.0), (8.0, 10.0), (13.0, 4.0), (18.0, 4.0)]);
            line(&[(8.0, 10.0), (13.0, 16.0), (18.0, 16.0)]);
            for (x, y) in [(2.0, 10.0), (18.0, 4.0), (18.0, 16.0)] {
                painter.circle_filled(p(x, y), 2.0, color);
            }
        }
        Icon::Plus => {
            line(&[(10.0, 3.0), (10.0, 17.0)]);
            line(&[(3.0, 10.0), (17.0, 10.0)]);
        }
        Icon::Inspector | Icon::Browser => {
            painter.rect_stroke(
                Rect::from_min_max(p(1.0, 3.0), p(19.0, 17.0)),
                2.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            let divider = if matches!(icon, Icon::Browser) {
                7.0
            } else {
                12.0
            };
            line(&[(divider, 3.0), (divider, 17.0)]);
        }
        Icon::Media => {
            painter.rect_stroke(
                Rect::from_min_max(p(2.0, 3.0), p(18.0, 17.0)),
                2.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.circle_stroke(p(13.5, 7.0), rect.width() / 20.0 * 1.5, stroke);
            line(&[
                (2.0, 14.0),
                (7.0, 9.0),
                (11.0, 13.0),
                (14.0, 10.0),
                (18.0, 14.0),
            ]);
        }
        Icon::Cathedral => {
            for radius in [8.0, 5.0] {
                let mut points = vec![p(10.0 - radius, 18.0), p(10.0 - radius, 10.0)];
                points.extend((0..=24).map(|i| {
                    let a = std::f32::consts::PI + i as f32 * std::f32::consts::PI / 24.0;
                    p(10.0 + radius * a.cos(), 10.0 + radius * a.sin())
                }));
                points.push(p(10.0 + radius, 18.0));
                painter.add(egui::Shape::line(points, stroke));
            }
            line(&[(1.0, 18.0), (19.0, 18.0)]);
        }
        Icon::Asterion => {
            for i in 0..6 {
                let a = i as f32 * std::f32::consts::TAU / 6.0;
                let x = 10.0 + a.cos() * 5.0;
                let y = 10.0 + a.sin() * 5.0;
                line(&[(10.0, 10.0), (10.0 + a.cos() * 9.0, 10.0 + a.sin() * 9.0)]);
                for delta in [-0.65, 0.65] {
                    line(&[
                        (x, y),
                        (x + (a + delta).cos() * 3.5, y + (a + delta).sin() * 3.5),
                    ]);
                }
            }
            painter.circle_filled(p(10.0, 10.0), rect.width() * 0.075, color);
        }
        Icon::Tunnel => {
            for r in [3., 6., 9.] {
                painter.circle_stroke(p(10., 10.), rect.width() * r / 20., stroke);
            }
            for i in 0..6 {
                let (y, x) = (i as f32 * std::f32::consts::TAU / 6.).sin_cos();
                line(&[(10. + 3. * x, 10. + 3. * y), (10. + 9. * x, 10. + 9. * y)]);
            }
        }
        Icon::Cymatics2 => {
            for angle in [0., std::f32::consts::FRAC_PI_2] {
                let points = (0..=64)
                    .map(|i| {
                        let a = i as f32 * std::f32::consts::TAU / 64.;
                        p(10., 10.) + Vec2::angled(a) * (4.8 + 3.4 * (3. * a + angle * 2.).cos())
                    })
                    .collect();
                painter.add(egui::Shape::line(points, stroke));
            }
        }
        Icon::Caldera => {
            for (y, r) in [(5., 9.), (10., 6.), (14., 3.5), (17., 1.5)] {
                painter.add(egui::Shape::ellipse_stroke(
                    p(10., y),
                    Vec2::new(r, r * 0.34),
                    stroke,
                ));
            }
        }
        Icon::Plume => {
            for i in 0..3 {
                let wave = (0..=24)
                    .map(|j| {
                        let t = j as f32 / 24.;
                        p(
                            5. + 5. * i as f32
                                + 2.6 * (t * std::f32::consts::TAU + 0.3 * i as f32).sin(),
                            18. - t * 16.,
                        )
                    })
                    .collect();
                painter.add(egui::Shape::line(wave, stroke));
            }
        }
        Icon::Floraison => {
            line(&[(10., 19.), (10., 4.)]);
            for y in [6., 12.] {
                for sign in [-1., 1.] {
                    line(&[
                        (10., y + 5.),
                        (10. + sign * 5., y + 4.),
                        (10. + sign * 8., y),
                        (10. + sign * 3., y + 1.),
                        (10., y + 5.),
                    ]);
                }
            }
            line(&[(7.5, 6.), (10., 1.), (12.5, 6.)]);
        }
        Icon::Aurelia => {
            let dome = (0..=32)
                .map(|i| {
                    let (y, x) = (i as f32 * std::f32::consts::PI / 32.).sin_cos();
                    p(10. + 8. * x, 11. - 8. * y)
                })
                .collect();
            painter.add(egui::Shape::line(dome, stroke));
            painter.add(egui::Shape::ellipse_stroke(
                p(10., 11.),
                Vec2::new(8., 2.),
                stroke,
            ));
            line(&[(7., 13.), (6., 16.)]);
            line(&[(10., 13.), (10., 18.)]);
            line(&[(13., 13.), (14., 16.)]);
        }
        Icon::Hologram => {
            let points = (0..120)
                .map(|i| {
                    let a = i as f32 * std::f32::consts::TAU / 120.;
                    let r = 6. + 3. * (3. * a).cos();
                    p(10. + r * (2. * a).cos(), 10. + r * (2. * a).sin())
                })
                .collect();
            painter.add(egui::Shape::closed_line(points, stroke));
        }
        Icon::Undertow => {
            let points = (0..=80)
                .map(|i| {
                    let t = i as f32 / 80.0;
                    let a = t * std::f32::consts::TAU * 1.8;
                    let r = 1.0 + t * 8.0;
                    p(10.0 + r * a.cos(), 10.0 + r * a.sin() * 0.8)
                })
                .collect();
            painter.add(egui::Shape::line(points, stroke));
        }
        Icon::Resonance => {
            for radius in [4.5, 6.5, 9.0] {
                let points = (0..=64)
                    .map(|i| {
                        let t = i as f32 * std::f32::consts::TAU / 64.0;
                        let r = radius * (0.3 + 0.7 * t.cos().abs());
                        p(10.0 + r * t.cos(), 10.0 + r * t.sin())
                    })
                    .collect();
                painter.add(egui::Shape::line(points, stroke));
            }
        }
        Icon::Rings2 => {
            for phase in [0., 2.094, 4.189] {
                let points = (0..=48)
                    .map(|i| {
                        let t = i as f32 * std::f32::consts::TAU / 48.;
                        let radius = 7. + 2. * (3. * t + phase).sin();
                        p(10. + radius * t.cos(), 10. + radius * t.sin())
                    })
                    .collect();
                painter.add(egui::Shape::line(points, stroke));
            }
        }
        Icon::Rings => {
            for angle in [-0.8_f32, 0.0, 0.8] {
                let (sa, ca) = angle.sin_cos();
                let points = (0..=40)
                    .map(|i| {
                        let t = i as f32 * std::f32::consts::TAU / 40.0;
                        let x = t.cos() * 9.0;
                        let y = t.sin() * 3.5;
                        p(10.0 + x * ca - y * sa, 10.0 + x * sa + y * ca)
                    })
                    .collect();
                painter.add(egui::Shape::line(points, stroke));
            }
        }
        Icon::Cylinder => {
            for y in [4.0, 16.0] {
                let points = (0..=32)
                    .map(|i| {
                        let t = i as f32 * std::f32::consts::TAU / 32.0;
                        p(10.0 + t.cos() * 7.5, y + t.sin() * 3.0)
                    })
                    .collect();
                painter.add(egui::Shape::line(points, stroke));
            }
            line(&[(2.5, 4.0), (2.5, 16.0)]);
            line(&[(17.5, 4.0), (17.5, 16.0)]);
        }
        Icon::Sphere => {
            painter.circle_stroke(p(10.0, 10.0), 8.5, stroke);
            for vertical in [true, false] {
                let points = (0..=32)
                    .map(|i| {
                        let t = i as f32 * std::f32::consts::TAU / 32.0;
                        p(
                            10.0 + t.cos() * if vertical { 4.0 } else { 8.5 },
                            10.0 + t.sin() * if vertical { 8.5 } else { 3.5 },
                        )
                    })
                    .collect();
                painter.add(egui::Shape::line(points, stroke));
            }
        }
        Icon::Waterfall => {
            line(&[
                (1.0, 7.0),
                (10.0, 2.0),
                (19.0, 7.0),
                (19.0, 15.0),
                (10.0, 20.0),
                (1.0, 15.0),
                (1.0, 7.0),
                (10.0, 12.0),
                (19.0, 7.0),
            ]);
            line(&[(10.0, 12.0), (10.0, 20.0)]);
            line(&[(3.0, 12.0), (5.0, 9.0), (7.0, 13.0)]);
        }
        Icon::Spectrogram => {
            for x in 0..4 {
                for y in 0..4 {
                    let cell = Rect::from_min_size(
                        p(1.0 + x as f32 * 5.0, 1.0 + y as f32 * 5.0),
                        Vec2::splat(3.0),
                    );
                    painter.rect_filled(
                        cell,
                        0.5,
                        color.gamma_multiply(if (x + y) % 3 == 0 { 0.4 } else { 1.0 }),
                    );
                }
            }
        }
        Icon::Flux => {
            for (x, y, radius) in [
                (3.0, 8.0, 1.1),
                (5.0, 13.0, 1.6),
                (9.0, 16.0, 1.0),
                (14.0, 15.0, 1.3),
                (17.0, 10.0, 1.6),
                (14.0, 5.0, 1.1),
                (9.0, 3.0, 1.4),
                (9.0, 9.0, 2.0),
                (3.0, 3.0, 0.7),
                (19.0, 18.0, 0.7),
            ] {
                painter.circle_filled(p(x, y), radius, color);
            }
            line(&[(5.0, 13.0), (9.0, 9.0), (14.0, 5.0)]);
        }
        Icon::Strata => {
            for y in [3.0, 8.0, 13.0] {
                line(&[
                    (1.0, y + 1.0),
                    (10.0, y - 1.0),
                    (19.0, y + 1.0),
                    (10.0, y + 5.0),
                    (1.0, y + 1.0),
                ]);
                line(&[(5.0, y + 0.1), (10.0, y + 2.5), (15.0, y + 0.1)]);
            }
        }
        Icon::Veroni => {
            line(&[
                (1.0, 5.0),
                (7.0, 1.0),
                (14.0, 3.0),
                (19.0, 9.0),
                (16.0, 17.0),
                (7.0, 19.0),
                (1.0, 13.0),
                (1.0, 5.0),
            ]);
            line(&[(7.0, 1.0), (8.0, 8.0), (1.0, 13.0)]);
            line(&[(8.0, 8.0), (14.0, 11.0), (19.0, 9.0)]);
            line(&[(14.0, 11.0), (12.0, 18.0)]);
            for (x, y) in [(4.0, 6.0), (13.0, 6.0), (7.0, 14.0)] {
                painter.circle_filled(p(x, y), 1.3, color);
            }
        }
        Icon::Oscilloscope => {
            painter.circle_stroke(p(10.0, 10.0), 9.0, stroke);
            line(&[
                (2.0, 10.0),
                (5.0, 10.0),
                (7.0, 4.0),
                (10.0, 16.0),
                (13.0, 4.0),
                (15.0, 10.0),
                (18.0, 10.0),
            ]);
        }
        Icon::Fullscreen | Icon::Restore => {
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let (outer, inner) = if matches!(icon, Icon::Fullscreen) {
                    (7.0, 3.0)
                } else {
                    (3.0, 7.0)
                };
                line(&[
                    (10.0 + x * inner, 10.0 + y * outer),
                    (10.0 + x * outer, 10.0 + y * outer),
                    (10.0 + x * outer, 10.0 + y * inner),
                ]);
            }
        }
        Icon::Pause => {
            for x in [5.0, 12.0] {
                painter.rect_filled(Rect::from_min_max(p(x, 4.0), p(x + 3.0, 16.0)), 0.5, color);
            }
        }
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![p(5.0, 3.0), p(17.0, 10.0), p(5.0, 17.0)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Bars => {
            for (x, height) in [(2.0, 7.0), (8.0, 15.0), (14.0, 11.0)] {
                painter.rect_filled(
                    Rect::from_min_max(p(x, 18.0 - height), p(x + 4.0, 18.0)),
                    0.6,
                    color,
                );
            }
        }
        Icon::Surface => {
            painter.add(egui::Shape::convex_polygon(
                vec![p(1.0, 16.0), p(7.0, 3.0), p(12.0, 9.0), p(19.0, 16.0)],
                color.gamma_multiply(0.3),
                stroke,
            ));
        }
        Icon::Lines | Icon::YLines => {
            for offset in [0.0, 5.0, 10.0] {
                let points = [
                    (2.0, 8.0 + offset),
                    (7.0, 2.0 + offset),
                    (12.0, 6.0 + offset),
                    (18.0, 8.0 + offset),
                ];
                let points: Vec<_> = points
                    .into_iter()
                    .map(|(x, y)| {
                        if matches!(icon, Icon::YLines) {
                            (y, x)
                        } else {
                            (x, y)
                        }
                    })
                    .collect();
                line(&points);
            }
        }
        Icon::Wireframe => {
            for t in [3.0, 10.0, 17.0] {
                line(&[(t, 2.0), (t, 18.0)]);
                line(&[(2.0, t), (18.0, t)]);
            }
        }
        Icon::Dots => {
            for x in [4.0, 10.0, 16.0] {
                for y in [4.0, 10.0, 16.0] {
                    painter.circle_filled(p(x, y), 1.6, color);
                }
            }
        }
        Icon::Stems => {
            for (x, y) in [(4.0, 10.0), (10.0, 3.0), (16.0, 7.0)] {
                line(&[(x, 18.0), (x, y)]);
                painter.circle_filled(p(x, y), 2.0, color);
            }
        }
        Icon::Waveform => line(&[
            (1.0, 10.0),
            (4.0, 10.0),
            (6.0, 3.0),
            (9.0, 17.0),
            (12.0, 5.0),
            (15.0, 10.0),
            (19.0, 10.0),
        ]),
        Icon::Close => {
            line(&[(5.0, 5.0), (15.0, 15.0)]);
            line(&[(15.0, 5.0), (5.0, 15.0)]);
        }
        Icon::Stereo => {
            painter.circle_stroke(p(6.0, 10.0), 5.0, stroke);
            painter.circle_stroke(p(14.0, 10.0), 5.0, stroke);
        }
        Icon::Settings => {
            // Eight teeth share the same outline weight as the toolbar glyphs.
            let points = (0..32)
                .map(|i| {
                    let angle = std::f32::consts::TAU * (i as f32 - 0.5) / 32.0;
                    let radius = if matches!(i % 4, 1 | 2) { 9.0 } else { 6.7 };
                    p(10.0, 10.0) + Vec2::angled(angle) * radius
                })
                .collect();
            painter.add(egui::Shape::closed_line(points, stroke));
            painter.circle_stroke(p(10.0, 10.0), 3.0, stroke);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_knob_icon_is_compact_and_clickable() {
        for icon in [Icon::Knob] {
            let context = egui::Context::default();
            let render = |events| {
                let mut clicked = false;
                let mut rect = Rect::NOTHING;
                let mut output = context.run_ui(
                    egui::RawInput {
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        ui.spacing_mut().interact_size.y = 24.0;
                        ui.spacing_mut().button_padding = Vec2::new(6.0, 3.0);
                        let response = sized_button(ui, icon, false, 24.0, "Macros");
                        rect = response.rect;
                        clicked = response.clicked();
                    },
                );
                output.textures_delta.clear();
                assert_eq!(rect.size(), Vec2::splat(24.0));
                (output, rect, clicked)
            };
            let (output, rect, _) = render(vec![]);
            assert!(
                !output
                    .shapes
                    .iter()
                    .any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if !text.galley.job.text.is_empty()))
            );
            let paths: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|shape| {
                    if let egui::Shape::Path(path) = &shape.shape {
                        Some(path.points.clone())
                    } else {
                        None
                    }
                })
                .collect();
            assert!(!paths.is_empty());
            assert!(
                output
                    .shapes
                    .iter()
                    .any(|shape| matches!(&shape.shape, egui::Shape::Circle(_)))
            );
            assert!(
                paths
                    .iter()
                    .flatten()
                    .all(|point| rect.shrink(3.0).contains(*point))
            );
            let pos = rect.center();
            for pressed in [true, false] {
                let (_, _, clicked) = render(vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
                if !pressed {
                    assert!(clicked);
                }
            }
        }
    }
}
