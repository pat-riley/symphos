use super::*;
use crate::{macros, modules::SettingsSection};

#[test]
fn macro_click_to_map_preserves_sources_and_undo_cross_scene_identity() {
    let mut app = app();
    app.scenes.store(app.capture_scene());
    let active = app.scenes.active_scene;
    let ctx = egui::Context::default();
    apply_style(&ctx, &app.theme);
    app.manager.library_open = false;
    app.panes[0].select_inspector_section(SettingsSection::Geometry);
    let signal = app
        .signal_ui
        .lock()
        .unwrap()
        .bank
        .add_source(crate::signals::Input::Lfo)
        .unwrap();
    app.scene_macros.project[0].signal = Some(signal);
    app.scene_macros.project[0].depth = -0.42;
    let manual = app.panes[0].copy_settings();
    let now = Instant::now();
    let frame = |app: &mut SymphosApp, events| {
        let output = workspace_frame(app, &ctx, now, events);
        app.process_macro_mapping(&ctx);
        output
    };
    let text_pos = |out: &egui::FullOutput, label: &str| {
        out.shapes
            .iter()
            .find_map(|s| {
                if let egui::Shape::Text(t) = &s.shape
                    && t.galley.job.text == label
                {
                    Some(t.pos + t.galley.size() * 0.5)
                } else {
                    None
                }
            })
            .unwrap_or_else(|| panic!("missing UI label {label}"))
    };
    let click = |app: &mut SymphosApp, pos: egui::Pos2| {
        app.begin_edit(true);
        frame(app, vec![egui::Event::PointerMoved(pos), button(pos, true)]);
        frame(app, vec![button(pos, false)]);
        let out = frame(app, vec![]);
        app.finish_edit();
        out
    };
    frame(&mut app, vec![]);
    let out = frame(&mut app, vec![]);
    let first = text_pos(&out, "+ Map parameter");
    click(&mut app, first);
    assert_eq!(macros::armed_slot(&ctx), Some(0));
    assert!(app.sidebar_open);
    assert!(app.inspecting_macro.is_none());
    for _ in 0..5 {
        frame(&mut app, vec![]);
    }
    let out = frame(&mut app, vec![]);
    click(&mut app, text_pos(&out, "Height"));
    assert_eq!(macros::armed_slot(&ctx), None);
    assert_eq!(app.inspecting_macro, Some(0));
    assert_eq!(
        app.scene_macros.project[0]
            .parameter
            .as_ref()
            .unwrap()
            .field,
        "height"
    );
    assert_eq!(app.scene_macros.project[0].signal, Some(signal));
    assert_eq!(app.scene_macros.project[0].depth, -0.42);
    assert_eq!(
        &app.scene_macros.project[0].target.as_ref().unwrap().pane,
        app.panes[0].instance_id()
    );
    assert_eq!(app.panes[0].copy_settings(), manual);
    assert!(app.capture_scene().validate());
    settle_drawers(&mut app, &ctx, now);
    let out = frame(&mut app, vec![]);
    click(&mut app, text_pos(&out, "+ Add destination"));
    assert_eq!(macros::armed_slot(&ctx), Some(0));
    for _ in 0..5 {
        frame(&mut app, vec![]);
    }
    let out = frame(&mut app, vec![]);
    click(&mut app, text_pos(&out, "Length X"));
    assert_eq!(
        app.scene_macros.project[0].destinations[0].parameter.field,
        "length_x"
    );
    assert!(app.scene_macros.project[0].contains(&app.panes[0].target_context(), "length_x"));
    assert_eq!(app.panes[0].copy_settings(), manual);
    assert_eq!(app.scene_macros.project[0].signal, Some(signal));
    assert!(app.capture_scene().validate());
    app.undo_edit(false);
    assert!(app.scene_macros.project[0].destinations.is_empty());
    app.undo_edit(false);
    assert!(app.scene_macros.project[0].parameter.is_none());
    assert_eq!(app.scene_macros.project[0].signal, Some(signal));
    app.undo_edit(true);
    assert_eq!(
        app.scene_macros.project[0]
            .parameter
            .as_ref()
            .unwrap()
            .field,
        "height"
    );
    app.undo_edit(true);
    assert_eq!(app.scene_macros.project[0].destinations.len(), 1);
    app.scene_action(crate::scenes::Action::New);
    assert!(
        app.scene_macros
            .project
            .iter()
            .all(|slot| slot.parameter.is_none())
    );
    app.scene_action(crate::scenes::Action::Switch(active));
    assert_eq!(
        app.scene_macros.project[0]
            .parameter
            .as_ref()
            .unwrap()
            .field,
        "height"
    );
    assert_eq!(app.scene_macros.project[0].signal, Some(signal));
    assert_eq!(app.scene_macros.project[0].destinations.len(), 1);
}

#[test]
fn macro_context_menu_maps_from_inspector_with_dock_closed() {
    let mut app = app();
    app.scenes.store(app.capture_scene());
    app.manager.library_open = false;
    app.scene_macros.open = false;
    app.inspect_panel(0);
    app.panes[0].select_inspector_section(SettingsSection::Geometry);
    let settings = app.panes[0].copy_settings();
    let ctx = egui::Context::default();
    apply_style(&ctx, &app.theme);
    let now = Instant::now();
    let frame = |app: &mut SymphosApp, events| {
        let output = workspace_frame(app, &ctx, now, events);
        app.process_macro_mapping(&ctx);
        output
    };
    let label_pos = |output: &egui::FullOutput, label: &str| {
        output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.job.text == label => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing UI label {label}"))
    };
    let secondary = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(&mut app, vec![]);
    let output = frame(&mut app, vec![]);
    let parameter = label_pos(&output, "Height");
    frame(
        &mut app,
        vec![
            egui::Event::PointerMoved(parameter),
            secondary(parameter, true),
        ],
    );
    frame(&mut app, vec![secondary(parameter, false)]);
    let output = frame(&mut app, vec![]);
    assert!(app.scene_macros.project[0].parameter.is_none());
    let item = label_pos(&output, "Map to Macro 1");
    app.begin_edit(true);
    frame(
        &mut app,
        vec![egui::Event::PointerMoved(item), button(item, true)],
    );
    frame(&mut app, vec![button(item, false)]);
    frame(&mut app, vec![]);
    app.finish_edit();
    assert_eq!(app.inspecting_macro, Some(0));
    assert!(app.scene_macros.open);
    assert_eq!(
        app.scene_macros.project[0]
            .parameter
            .as_ref()
            .unwrap()
            .field,
        "height"
    );
    assert_eq!(app.panes[0].copy_settings(), settings);
    app.inspect_panel(0);
    let rgb = [80, 193, 238];
    app.scene_macros.project[0].color = Some(rgb);
    let knob_color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    let output = frame(&mut app, vec![]);
    let parameter = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text)
                if text.galley.job.text == "Height"
                    && text.pos.x > ctx.content_rect().center().x =>
            {
                Some(text.galley.rect.translate(text.pos.to_vec2()))
            }
            _ => None,
        })
        .expect("Height label in the inspector");
    assert!(
        output.shapes.iter().any(|shape| {
            let egui::Shape::Text(text) = &shape.shape else {
                return false;
            };
            let center = text.pos + text.galley.size() * 0.5;
            text.galley.job.text == "1"
                && parameter.y_range().contains(center.y)
                && (0.0..=12.0).contains(&(text.pos.x - parameter.right()))
                && text.galley.job.sections[0].format.color == knob_color
        }),
        "Macro 1 should follow the Height label in the knob's color"
    );
    assert!(output.shapes.iter().any(|shape| {
        matches!(&shape.shape, egui::Shape::Circle(dot)
            if dot.radius == 3.0 && dot.fill == knob_color && dot.center.y > parameter.bottom())
    }));
    app.undo_edit(false);
    assert!(app.scene_macros.project[0].parameter.is_none());
}

#[test]
fn adding_factory_scene_persists_a_valid_preview() {
    let mut app = app();
    app.scenes.store(app.capture_scene());
    app.scene_library_command(crate::scenes::library::Command::Factory(0));
    let scene = app.scenes.current().unwrap();
    assert_eq!(scene.name, crate::scenes::packs::all()[0].name);
    assert!(scene.preview.as_ref().is_some_and(|p| p.valid()));
}

#[test]
#[ignore = "requires Metal or Vulkan"]
fn render_scene_and_visual_preset_browsers() {
    use crate::recording::render::tests::block_on;
    use eframe::egui_wgpu::{self, wgpu};
    let state = block_on(egui_wgpu::RenderState::create(
        &Default::default(),
        &wgpu::Instance::default(),
        None,
        Default::default(),
    ))
    .unwrap();
    let scope = state.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut app = app();
    app.theme = crate::theme::ThemeChoice::Live.resolve(&app.theme);
    app.scenes.store(app.capture_scene());
    for (index, pack) in crate::scenes::packs::all().iter().take(5).enumerate() {
        app.scenes
            .insert(pack.name.into(), pack.state.clone())
            .unwrap();
        app.scenes.current_mut().unwrap().preview = crate::scenes::packs::scene_preview(index);
    }
    app.scenes.active_scene = 1;
    let mut preview = app.scene_library.presets.clone();
    preview
        .insert("My festival preset".into(), app.capture_scene(), None)
        .unwrap();
    app.scene_library.presets = preview;
    for mode in [
        "scene-library",
        "scene-launcher",
        "visual-presets",
        "instrument-presets",
    ] {
        for [w, h] in [[1440, 900], [900, 680], [640, 510]] {
            let ctx = egui::Context::default();
            apply_style(&ctx, &app.theme);
            app.scene_library.reset_project();
            let screen = egui_wgpu::ScreenDescriptor {
                size_in_pixels: [w, h],
                pixels_per_point: 1.0,
            };
            let extent = wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            };
            let texture = state.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Scene library verification"),
                size: extent,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: state.target_format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            let mut library = crate::scenes::library::Library::default();
            library.open(&app.scenes);
            library.presets = app.scene_library.presets.clone();
            let mut manager = workspace_ui::Manager::default();
            manager.open_presets(if mode == "instrument-presets" {
                Scope::Component
            } else {
                Scope::View
            });
            for _ in 0..4 {
                let out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(w as f32, h as f32),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        ui.painter()
                            .rect_filled(ui.max_rect(), 0.0, app.theme.background);
                        match mode {
                            "scene-library" => {
                                library.show(ui, ui.max_rect(), &app.scenes);
                            }
                            "scene-launcher" => {
                                app.manager.library_open = true;
                                app.session_dock(ui, ui.max_rect());
                            }
                            _ => {
                                manager.dialogs(ui.ctx(), &app.storage, ModuleKind::Filament);
                            }
                        }
                    },
                );
                super::presentation_tests::paint_editor(&state, &ctx, &screen, &view, out);
            }
            let stride = (w * 4).div_ceil(256) * 256;
            let read = state.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: u64::from(stride * h),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut encoder = state.device.create_command_encoder(&Default::default());
            encoder.copy_texture_to_buffer(
                texture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &read,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(stride),
                        rows_per_image: Some(h),
                    },
                },
                extent,
            );
            state.queue.submit([encoder.finish()]);
            read.slice(..)
                .map_async(wgpu::MapMode::Read, |result| result.unwrap());
            state
                .device
                .poll(wgpu::PollType::wait_indefinitely())
                .unwrap();
            let bytes = read.slice(..).get_mapped_range().unwrap();
            let mut rgba: Vec<_> = bytes
                .chunks_exact(stride as usize)
                .flat_map(|r| r[..w as usize * 4].iter().copied())
                .collect();
            if matches!(
                state.target_format,
                wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
            ) {
                for pixel in rgba.as_chunks_mut::<4>().0 {
                    pixel.swap(0, 2);
                }
            }
            let path =
                std::env::temp_dir().join(format!("symphos-{mode}-{}-{w}.png", std::process::id()));
            image::save_buffer(&path, &rgba, w, h, image::ColorType::Rgba8).unwrap();
            eprintln!("{}", path.display());
        }
    }
    assert!(block_on(scope.pop()).is_none());
}
