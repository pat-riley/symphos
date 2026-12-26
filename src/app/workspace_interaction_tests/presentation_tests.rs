use super::*;
use crate::layers::{self, Blend, Layer};
#[test]
fn mix_survives_portable_save_undo_and_layer_removal() {
    let mut app = app();
    let ctx = egui::Context::default();
    app.begin_edit(true);
    layers::feature(&mut app.panes, 1);
    app.panes[0].layer = Some(Layer {
        order: 1,
        blend: Blend::Add,
        x: 0.25,
        ..Default::default()
    });
    app.panes[2].layer = Some(Layer {
        opacity: 0.42,
        ..Default::default()
    });
    let artwork = crate::media::tests::image("artwork.png");
    app.panes[0].layer_image = Some(artwork.clone());
    let macros = &mut app.scene_macros;
    macros.snapshots.capture(0, &macros.slots, &app.panes);
    app.finish_edit();
    let stack = |app: &SymphosApp| layers::stack(&app.panes, &app.open_panes());
    assert_eq!(stack(&app), [2, 0]);
    app.undo_edit(false);
    assert!(stack(&app).is_empty());
    app.undo_edit(true);
    assert_eq!(stack(&app), [2, 0]);
    let path = std::env::temp_dir().join(format!("symphos-layers-{}.symphos", std::process::id()));
    crate::project::Project::capture(app.workspace(&ctx))
        .save(&path)
        .unwrap();
    let mut reopened = super::app();
    reopened.open_project(&path);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(stack(&reopened), [2, 0]);
    assert!(reopened.panes[1].featured);
    assert_eq!(reopened.panes[0].layer_image.as_ref(), Some(&artwork));
    assert!(crate::media::scene_images(&reopened.capture_scene()).any(|a| a == &artwork));
    assert_eq!(reopened.panes[2].layer.unwrap().opacity, 0.42);
    reopened.close_pane(0);
    assert_eq!(stack(&reopened), [2]);
    assert_eq!(
        reopened.scene_macros.snapshots.looks[0]
            .as_ref()
            .unwrap()
            .layers
            .len(),
        1
    );
    assert!(reopened.capture_scene().validate());
    reopened.close_pane(2);
    assert!(reopened.scene_macros.snapshots.looks[0].is_none());
    assert!(reopened.capture_scene().validate());
}

#[test]
fn browser_and_export_coexist_and_leave_other_docks_reachable() {
    let mut app = app();
    let ctx = egui::Context::default();
    app.output = crate::output::Window::new(None);
    let now = Instant::now();
    workspace_frame(&mut app, &ctx, now, vec![]);
    workspace_frame(&mut app, &ctx, now, vec![]);
    let click = |app: &mut SymphosApp, id: egui::Id| {
        let pos = ctx.data(|d| d.get_temp::<Rect>(id)).unwrap().center();
        workspace_frame(
            app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(pos), button(pos, true)],
        );
        workspace_frame(app, &ctx, now, vec![button(pos, false)]);
    };
    app.manager.library_open = true;
    settle_drawers(&mut app, &ctx, now);
    assert!(
        app.manager.browser_tab == workspace_ui::BrowserTab::Visualizers
            && app.manager.library_open
    );
    click(&mut app, egui::Id::new(("test-dock-toggle", "Export")));
    assert!(app.recording.open);
    let record = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new("test-export-transport")))
        .unwrap();
    assert!(ctx.content_rect().contains_rect(record));
    assert!(!app.scene_macros.open);
    assert!(!app.signal_ui.lock().unwrap().show_signals);
    click(&mut app, egui::Id::new(("test-dock-toggle", "Macros")));
    assert!(!app.recording.open && app.scene_macros.open);
    app.toggle_export();
    app.toggle_signals();
    assert!(app.signal_ui.lock().unwrap().show_signals);
    assert!(!app.recording.open);
}

#[test]
#[ignore = "requires Metal or Vulkan to render the editor and both previews"]
fn render_export_editor() {
    render_studio("export", workspace_ui::BrowserTab::Visualizers);
}

#[test]
#[ignore = "requires Metal or Vulkan"]
fn render_linked_macros() {
    render_studio("linked-macros", workspace_ui::BrowserTab::Visualizers);
}

#[test]
#[ignore = "requires Metal or Vulkan"]
fn render_mixer_editor() {
    render_studio("browser", workspace_ui::BrowserTab::Visualizers);
    render_studio("mixer", workspace_ui::BrowserTab::Visualizers);
    render_studio("colors", workspace_ui::BrowserTab::Colors);
    render_studio("scenes", workspace_ui::BrowserTab::Visualizers);
    render_studio("starters", workspace_ui::BrowserTab::Visualizers);
}

#[test]
#[ignore = "requires Metal or Vulkan"]
fn render_pane_audio_editor() {
    for name in [
        "signals",
        "signals-mixed",
        "macros",
        "macros-flat",
        "docked",
        "master-inspector",
    ] {
        render_studio(name, workspace_ui::BrowserTab::Visualizers);
    }
}

#[test]
#[ignore = "requires Metal or Vulkan"]
fn render_pane_source_views() {
    render_studio("pane-source-views", workspace_ui::BrowserTab::Visualizers);
}

#[test]
#[ignore = "requires Metal or Vulkan to inspect settings and pane edges"]
fn render_settings_and_edge_to_edge_panes() {
    for name in [
        "settings-theme",
        "settings-display",
        "settings-audio",
        "settings-midi",
        "settings-controller",
        "settings-analysis",
        "settings-help",
        "pane-gaps",
        "pane-flat",
    ] {
        render_studio(name, workspace_ui::BrowserTab::Visualizers);
    }
}

#[test]
#[ignore = "sustained GPU and editor performance test"]
fn benchmark_master_editor() {
    use crate::recording::render::tests::block_on;
    use eframe::egui_wgpu::{self, wgpu};
    use std::time::Duration;

    let state = block_on(egui_wgpu::RenderState::create(
        &Default::default(),
        &wgpu::Instance::default(),
        None,
        Default::default(),
    ))
    .unwrap();
    let scope = state.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut app = app();
    app.output = crate::output::Window::new(Some(state.clone()));
    app.manager.library_open = false;
    app.scene_macros.open = false;
    app.status = AudioStatus::Streaming;
    app.panes = [
        ModuleKind::Waterfall,
        ModuleKind::Filament,
        ModuleKind::Cymatics,
        ModuleKind::Spectrum,
    ]
    .map(ModulePane::new)
    .into();
    for (index, pane) in app.panes.iter_mut().enumerate() {
        pane.layer = Some(Layer {
            order: index,
            opacity: 0.78,
            blend: Blend::Screen,
            ..Default::default()
        });
    }
    app.scene_macros.master.fx.bloom = 0.28;
    let ctx = egui::Context::default();
    apply_style(&ctx, &app.theme);
    let screen = egui_wgpu::ScreenDescriptor {
        size_in_pixels: [2880, 1800],
        pixels_per_point: 2.,
    };
    let texture = state.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Retina editor performance"),
        size: wgpu::Extent3d {
            width: screen.size_in_pixels[0],
            height: screen.size_in_pixels[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: state.target_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let frames: Vec<_> = (0..16)
        .map(|step| {
            let bass = 0.04 + 0.26 * (step as f32 * 0.42).sin().abs();
            crate::analysis::test_audio_frame(&[(60., bass), (440., 0.12), (5400., 0.04)])
        })
        .collect();
    let origin = Instant::now();
    let mut sequence = 0u64;
    for (docked, fps) in [(false, 60), (false, 120), (true, 120), (true, 60)] {
        app.render_fps = fps;
        app.studio.master_view = !docked;
        app.studio.master_pane = docked.then_some(Edge::Right);
        app.studio.master_fraction = 0.5;
        let start = Instant::now();
        let period = Duration::from_secs_f64(1. / f64::from(fps));
        let mut tick = 0;
        let mut render_times = Vec::new();
        let mut reported_fps = Vec::new();
        while start.elapsed() < Duration::from_secs(25) {
            let now = Instant::now();
            let mut snapshot = frames[(tick / 8) % frames.len()].clone();
            sequence += 1;
            snapshot.sequence = sequence;
            for pane in &mut app.panes {
                pane.ingest_input(&[], &snapshot);
            }
            let mut input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440., 900.))),
                time: Some(now.duration_since(origin).as_secs_f64()),
                predicted_dt: period.as_secs_f32(),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(screen.pixels_per_point);
            let out = ctx.run_ui(input, |ui| {
                app.render_outputs(ui.ctx(), &snapshot);
                let rect = ui.available_rect_before_wrap();
                app.workspace_view(ui, rect, &snapshot, now);
            });
            paint_editor(&state, &ctx, &screen, &view, out);
            if start.elapsed() > Duration::from_secs(3) {
                render_times.push(now.elapsed().as_secs_f32() * 1000.);
                if let Some((_, _, actual, _)) = app.output.metrics() {
                    reported_fps.push(actual);
                }
            }
            tick += 1;
            let next = start + period.mul_f64(tick as f64);
            if next < Instant::now() {
                // Drop missed display refreshes rather than running a burst.
                tick = (start.elapsed().as_secs_f64() / period.as_secs_f64()).ceil() as usize;
            }
            std::thread::sleep(
                (start + period.mul_f64(tick as f64)).saturating_duration_since(Instant::now()),
            );
        }
        state
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        render_times.sort_by(f32::total_cmp);
        let p95 = render_times[(render_times.len() as f32 * 0.95) as usize];
        let average = reported_fps.iter().sum::<f32>() / reported_fps.len() as f32;
        let (size, target, _, skipped) = app.output.metrics().unwrap();
        assert_eq!(target, fps);
        assert!(size[0] >= if docked { 1280 } else { 2560 });
        eprintln!(
            "Retina editor docked={docked}, {}x{}, {fps} target: {:.1} Master FPS, {:.2} ms CPU p95, {skipped} GPU busy skips",
            size[0], size[1], average, p95
        );
    }
    assert!(block_on(scope.pop()).is_none());
}

fn render_studio(name: &str, tab: workspace_ui::BrowserTab) {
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
    app.output = crate::output::Window::new(Some(state.clone()));
    app.manager.library_open = true;
    app.manager.browser_tab = tab;
    if matches!(name, "scenes" | "linked-macros") {
        app.manager.library_open = false;
        app.scenes = crate::scenes::Book::new(app.capture_scene());
        app.toggle_scenes();
        for (i, pack) in crate::scenes::packs::all().iter().take(6).enumerate() {
            app.scenes
                .insert(pack.name.into(), pack.state.clone())
                .unwrap();
            app.scenes.current_mut().unwrap().preview = crate::scenes::packs::scene_preview(i);
        }
        app.scenes.active_scene = 1;
        app.theme = crate::theme::ThemeChoice::Live.resolve(&app.theme);
    } else if name.starts_with("settings-") || matches!(name, "pane-gaps" | "pane-flat") {
        app.appearance.theme = crate::theme::ThemeChoice::Live;
        app.theme = app.appearance.theme.resolve(&app.automatic_theme);
        app.manager.library_open = false;
        app.scene_macros.open = false;
        app.appearance.show_panel_gaps = name != "pane-flat";
        app.settings_window.open = name.starts_with("settings-");
        app.settings_window.category = match name {
            "settings-display" => settings::Category::Display,
            "settings-audio" => settings::Category::Audio,
            "settings-midi" => settings::Category::Midi,
            "settings-controller" => settings::Category::Controller,
            "settings-analysis" => settings::Category::Analysis,
            "settings-help" => settings::Category::Help,
            _ => settings::Category::Theme,
        };
    } else if name == "pane-source-views" {
        app.manager.library_open = false;
        app.scene_macros.open = false;
    } else if matches!(
        name,
        "starters"
            | "signals"
            | "signals-mixed"
            | "macros"
            | "macros-flat"
            | "docked"
            | "master-inspector"
    ) {
        app.manager.library_open = false;
        app.appearance.show_panel_gaps = name != "macros-flat";
        app.studio.master_pane = Some(Edge::Right);
        app.studio.master_fraction = 0.58;
        if name == "signals" {
            app.toggle_signals();
        } else if name == "signals-mixed" {
            app.toggle_signals();
            let mut panel = app.signal_ui.lock().unwrap();
            panel
                .bank
                .add_source(crate::signals::Input::System)
                .unwrap();
            let id = panel
                .bank
                .add_source(crate::signals::Input::System)
                .unwrap();
            panel
                .bank
                .channels
                .iter_mut()
                .find(|d| d.id == id)
                .unwrap()
                .set_signal_kind(crate::signals::guided::Kind::Bass);
            panel.bank.sync_audio_channels();
            panel.bank.add_source(crate::signals::Input::Lfo).unwrap();
            panel.bank.add_source(crate::signals::Input::Midi).unwrap();
        } else if name == "docked" {
            app.open_mixer();
        } else if name == "master-inspector" {
            app.open_mixer();
            app.inspect_mix(None);
            app.scene_macros.master.fx.bloom = 0.28;
        } else {
            app.scene_macros.open = true;
        }
    } else if name == "browser" {
        app.theme = crate::theme::ThemeChoice::Live.resolve(&app.theme);
        app.manager.reveal_instrument(ModuleKind::Spectrum);
    } else if name == "export" {
        app.toggle_export();
    } else {
        app.open_mixer();
        app.studio.master_view = name != "scenes";
        app.scene_macros.master.fx.bloom = 0.28;
        app.scene_macros.master.fx.vignette = 0.38;
        app.scene_macros.master.fx.saturation = 1.17;
    }
    app.status = AudioStatus::Streaming;
    app.panes = [ModuleKind::Tunnel, ModuleKind::Hologram]
        .map(ModulePane::new)
        .into();
    app.tiles = Some(Tile::split(
        Axis::Horizontal,
        0.5,
        Tile::Pane(0),
        Tile::Pane(1),
    ));
    app.panes[0].rename_channel("Bass sculpture");
    app.panes[0].layer = Some(Layer {
        opacity: 0.80,
        ..Default::default()
    });
    app.panes[1].layer = Some(Layer {
        scale: 0.76,
        order: 1,
        ..Default::default()
    });
    if name == "pane-source-views" {
        app.panes.push(ModulePane::new(ModuleKind::Spectrum));
        app.tiles = Some(Tile::split(
            Axis::Horizontal,
            0.47,
            Tile::split(Axis::Vertical, 0.5, Tile::Pane(0), Tile::Pane(1)),
            Tile::Pane(2),
        ));
        app.apply_pane_content(1, pane_menu::PaneContent::Visualizer(0));
        app.apply_pane_content(2, pane_menu::PaneContent::Master);
        // A pinned audience output must still allow a separate live Master view.
        app.output.follow = false;
    }
    if matches!(name, "starters" | "browser") {
        app.scene_macros.slots = Default::default();
        for i in app.open_panes() {
            app.scene_macros.add_starters(&app.panes, i);
        }
        if !app.scene_macros.open {
            app.toggle_macros();
        }
        app.dock_height = 320.;
    }
    if matches!(name, "scenes" | "linked-macros") {
        let look = app.scenes.scenes[3].clone();
        app.scenes.active_scene = look.id;
        app.apply_scene(look.state);
        if name == "linked-macros" {
            app.toggle_macros();
            app.inspecting_macro = Some(0);
            let slots = &mut app.scene_macros.slots;
            for i in 1..=2 {
                let source = std::mem::take(&mut slots[i]);
                slots[0].destinations.push(crate::macros::Destination {
                    target: source.target.unwrap(),
                    parameter: source.parameter.unwrap(),
                    travel: if i == 1 {
                        crate::macros::Travel {
                            start: 0.85,
                            end: 0.15,
                        }
                    } else {
                        Default::default()
                    },
                });
            }
            slots[1] = std::mem::take(&mut slots[3]);
            slots[0].signal = app
                .signal_ui
                .lock()
                .unwrap()
                .bank
                .add_source(crate::signals::Input::Lfo);
            slots[0].name = Some("Unfurl".into());
        }
        app.dock_height = 320.;
    }
    let mut frame = crate::analysis::test_audio_frame(&[(60., 0.2), (440., 0.1), (5400., 0.04)]);
    let mut processor = crate::signals::Processor::default();
    if name == "signals" {
        let mut panel = app.signal_ui.lock().unwrap();
        app.panes[0].audio_input = input_routing::add_route(
            &mut panel.bank,
            "Bass",
            crate::signals::inserts::Effect::LowPass { hz: 180. },
        )
        .unwrap();
    }
    for size in [[1440, 900], [900, 680], [640, 510]] {
        let ctx = egui::Context::default();
        apply_style(&ctx, &app.theme);
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("visual-output-format"), state.target_format));
        if matches!(name, "linked-macros" | "starters" | "scenes" | "browser") {
            ctx.data_mut(|d| {
                d.insert_temp(
                    egui::Id::new(crate::signals::ui::CONTEXT_KEY),
                    app.signal_ui.clone(),
                )
            });
        }
        app.sidebar_open = size[0] >= 1200 || name == "linked-macros";
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: size,
            pixels_per_point: 1.,
        };
        let extent = wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        };
        let device = &state.device;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            format: state.target_format,
            dimension: wgpu::TextureDimension::D2,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            label: None,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        for tick in 0..6 {
            frame.sequence += 1;
            if matches!(name, "signals" | "signals-mixed" | "linked-macros") {
                frame.signals = None;
                frame.signals = Some(
                    processor
                        .step(
                            &app.signal_ui.lock().unwrap().bank,
                            &frame,
                            frame.sequence as f64 / 60.,
                            true,
                        )
                        .into(),
                );
                let mut panel = app.signal_ui.lock().unwrap();
                panel.snapshot = frame.signals.as_ref().unwrap().clone();
                panel.advance_learning();
            }
            for pane in &mut app.panes {
                pane.ingest_input(&[], &frame);
            }
            let out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        Pos2::ZERO,
                        Vec2::new(size[0] as f32, size[1] as f32),
                    )),
                    time: Some(tick as f64 / 10.),
                    ..Default::default()
                },
                |ui| {
                    ui.painter()
                        .rect_filled(ui.max_rect(), 0., app.theme.background);
                    app.render_outputs(ui.ctx(), &frame);
                    let rect = ui.available_rect_before_wrap();
                    app.workspace_view(ui, rect, &frame, Instant::now());
                    if app.settings_window.open {
                        app.show_settings(ui.ctx(), &frame);
                    }
                },
            );
            paint_editor(&state, &ctx, &screen, &view, out);
        }
        if name == "export" {
            let record = ctx
                .data(|d| d.get_temp::<Rect>(egui::Id::new("test-export-transport")))
                .unwrap();
            assert!(ctx.content_rect().contains_rect(record));
        } else if app.studio.mixer {
            let master = ctx
                .data(|d| d.get_temp::<Rect>(egui::Id::new(("mix-fader", None::<usize>))))
                .unwrap();
            assert!(
                master.is_positive() && ctx.content_rect().contains_rect(master),
                "{master:?}"
            );
        }
        let stride = (size[0] * 4).div_ceil(256) * 256;
        let read = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            size: u64::from(stride * size[1]),
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &read,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: Some(size[1]),
                },
            },
            extent,
        );
        state.queue.submit([encoder.finish()]);
        read.slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let pixels = read.slice(..).get_mapped_range().unwrap();
        let mut bytes: Vec<_> = pixels
            .chunks_exact(stride as usize)
            .flat_map(|row| row[..size[0] as usize * 4].iter().copied())
            .collect();
        if matches!(
            state.target_format,
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        ) {
            for pixel in bytes.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
        }
        let path = std::env::temp_dir().join(format!(
            "symphos-{name}-{}-{}.png",
            std::process::id(),
            size[0]
        ));
        image::save_buffer(&path, &bytes, size[0], size[1], image::ColorType::Rgba8).unwrap();
        eprintln!("{}", path.display());
    }
    assert!(block_on(scope.pop()).is_none());
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "uses Metal, AVFoundation and an isolated demo analysis worker"]
fn record_across_editor_scene_switches() {
    use crate::{project_menu::Action, recording::render::tests::block_on};
    use eframe::egui_wgpu::{self, wgpu};
    use std::time::Duration;
    let state = block_on(egui_wgpu::RenderState::create(
        &Default::default(),
        &wgpu::Instance::default(),
        None,
        Default::default(),
    ))
    .unwrap();
    let scope = state.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut app = app();
    app.output = crate::output::Window::new(Some(state.clone()));
    app.recording = crate::recording::Recorder::new(Some(state.clone()));
    app.status = AudioStatus::Streaming;
    app.output.fade_seconds = 0.25;
    app.panes = [ModuleKind::Tunnel, ModuleKind::Hologram]
        .map(ModulePane::new)
        .into();
    app.tiles = Some(Tile::split(
        Axis::Horizontal,
        0.5,
        Tile::Pane(0),
        Tile::Pane(1),
    ));
    layers::feature(&mut app.panes, 0);
    app.scenes = crate::scenes::Book::new(app.capture_scene());
    app.scene_action(crate::scenes::Action::Duplicate);
    app.panes[0].layer = Some(Layer::default());
    app.panes[1].layer = Some(Layer {
        order: 1,
        scale: 0.72,
        ..Default::default()
    });
    app.scene_macros.master.fx.bloom = 0.25;
    app.panes[1].layer.as_mut().unwrap().fx.grain = 0.10;
    app.scene_action(crate::scenes::Action::Switch(1));
    let ctx = egui::Context::default();
    apply_style(&ctx, &app.theme);
    app.menu_action(&ctx, Action::Recording);
    assert!(app.recording.open);
    let path =
        std::env::temp_dir().join(format!("symphos-editor-scenes-{}.mp4", std::process::id()));
    app.recording.start(path.clone(), 48000).unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut start = None;
    let mut step = 0;
    let screen = egui_wgpu::ScreenDescriptor {
        size_in_pixels: [1300, 820],
        pixels_per_point: 1.,
    };
    let texture = state.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Editor during real time recording"),
        size: wgpu::Extent3d {
            width: 1300,
            height: 820,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: state.target_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    while app.recording.busy() {
        let now = Instant::now();
        assert!(now < deadline);
        app.recording.poll();
        let snapshot = app.engine.analysis().snapshot.load_full();
        for pane in &mut app.panes {
            pane.ingest_input(&[], &snapshot);
        }
        let out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1300., 820.))),
                ..Default::default()
            },
            |ui| {
                app.render_outputs(ui.ctx(), &snapshot);
                let rect = ui.available_rect_before_wrap();
                app.workspace_view(ui, rect, &snapshot, now);
            },
        );
        paint_editor(&state, &ctx, &screen, &view, out);
        if app.recording.preview().is_some() {
            let origin = *start.get_or_insert_with(Instant::now);
            let seconds = origin.elapsed().as_secs_f64();
            if seconds >= 1.0 && step == 0 {
                app.toggle_macros();
                assert!(!app.recording.open);
                app.scene_action(crate::scenes::Action::Switch(2));
                assert_eq!(layers::stack(&app.panes, &app.open_panes()), [0, 1]);
                step += 1;
            } else if seconds >= 2.0 && step == 1 {
                app.scene_action(crate::scenes::Action::Switch(1));
                assert!(app.panes[0].featured);
                step += 1;
            } else if seconds >= 3.0 && step == 2 {
                assert!(app.menu_item_state(&ctx, Action::ToggleRecording).enabled);
                app.menu_action(&ctx, Action::ToggleRecording);
                step += 1;
            }
            let next = origin + Duration::from_secs_f64(((seconds * 120.).floor() + 1.) / 120.);
            std::thread::sleep(next.saturating_duration_since(Instant::now()));
        } else {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    assert_eq!(step, 3);
    assert!(!app.recording.open);
    assert!(path.metadata().unwrap().len() > 50000);
    eprintln!("Editor recording: {}", path.display());
    assert!(block_on(scope.pop()).is_none());
}

pub(super) fn paint_editor(
    state: &eframe::egui_wgpu::RenderState,
    ctx: &egui::Context,
    screen: &eframe::egui_wgpu::ScreenDescriptor,
    view: &eframe::egui_wgpu::wgpu::TextureView,
    mut out: egui::FullOutput,
) {
    use eframe::egui_wgpu::wgpu;
    let device = &state.device;
    let jobs = ctx.tessellate(out.shapes, screen.pixels_per_point);
    let mut renderer = state.renderer.write();
    for (id, deltas) in out.textures_delta.set.drain() {
        for delta in deltas {
            renderer.update_texture(device, &state.queue, id, &delta);
        }
    }
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut cmds = renderer.update_buffers(device, &state.queue, &mut encoder, &jobs, screen);
    {
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            })
            .forget_lifetime();
        renderer.render(&mut pass, &jobs, screen);
    }
    cmds.push(encoder.finish());
    state.queue.submit(cmds);
    for id in out.textures_delta.free.drain() {
        renderer.free_texture(&id);
    }
}

#[test]
fn mixer_looks_reopen_with_grades_and_independent_controller_bindings() {
    let mut app = app();
    app.toggle_layer(0);
    app.toggle_layer(1);
    app.scene_macros.capture_mix(0, &app.panes);
    app.scene_macros.master.fx.bloom = 0.8;
    app.scene_macros.master.level = 0.5;
    let layer = app.panes[1].layer.as_mut().unwrap();
    layer.fx.grain = 0.5;
    layer.blend = Blend::SoftLight;
    app.scene_macros.capture_mix(1, &app.panes);
    app.mixer_midi(&crate::midi::test_snapshot(&[]));
    app.studio.learn = Some((Some(1), 0));
    app.mixer_midi(&crate::midi::test_snapshot(&[0xb0, 7, 64]));
    assert_eq!(app.panes[1].layer.unwrap().opacity, 64. / 127.);
    app.studio.learn = Some((None, 1));
    let input = crate::midi::test_snapshot(&[0xb0, 7, 64, 0xb0, 9, 100]);
    app.mixer_midi(&input);
    assert_eq!(app.scene_macros.master.level, 100. / 127.);
    app.scene_macros.morph_mix(0.5, &mut app.panes);
    app.mixer_midi(&input);
    assert_eq!(app.scene_macros.master.level, 0.75);
    assert_eq!(app.scene_macros.master.fx.bloom, 0.4);
    let path = std::env::temp_dir().join(format!("symphos-fx-{}.symphos", std::process::id()));
    crate::project::Project::capture(app.workspace(&egui::Context::default()))
        .save(&path)
        .unwrap();
    let mut reopened = super::app();
    reopened.open_project(&path);
    std::fs::remove_file(path).unwrap();
    assert_eq!(app.scene_macros.master, reopened.scene_macros.master);
    let layer = reopened.panes[1].layer.unwrap();
    assert_eq!(layer.blend, Blend::SoftLight);
    assert_eq!(layer.fx.grain, 0.25);
    reopened.scene_macros.recall_mix(0, &mut reopened.panes);
    assert_eq!(reopened.scene_macros.master.cc.unwrap().number, 9);
    assert_eq!(reopened.panes[1].layer.unwrap().cc.unwrap().number, 7);
    assert_eq!(reopened.scene_macros.master.fx.bloom, 0.);
    assert_eq!(reopened.panes[1].layer.unwrap().fx.grain, 0.);
    assert!(reopened.capture_scene().validate());
}

#[test]
fn channel_names_follow_stable_visualizers_across_routing_undo_and_project_save() {
    let mut app = app();
    let ctx = egui::Context::default();
    let now = Instant::now();
    let original = app.panes[0].instance_id().to_owned();
    let route = app
        .signal_ui
        .lock()
        .unwrap()
        .bank
        .add_source(crate::signals::Input::System)
        .unwrap();
    app.panes[0].audio_input = crate::signals::audio::Connection::Input(route);
    app.open_mixer();
    workspace_frame(&mut app, &ctx, now, vec![]);
    workspace_frame(&mut app, &ctx, now, vec![]);
    let title = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("test-mixer-title", Some(0usize)))))
        .unwrap()
        .center();
    for pressed in [true, false] {
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![
                egui::Event::PointerMoved(title),
                egui::Event::PointerButton {
                    pos: title,
                    button: egui::PointerButton::Secondary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
    let out = workspace_frame(&mut app, &ctx, now, vec![]);
    let rename = out
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.job.text == "Rename channel…" => {
                Some(t.pos + t.galley.size() * 0.5)
            }
            _ => None,
        })
        .unwrap();
    workspace_frame(
        &mut app,
        &ctx,
        now,
        vec![egui::Event::PointerMoved(rename), button(rename, true)],
    );
    workspace_frame(&mut app, &ctx, now, vec![button(rename, false)]);
    assert!(app.studio.rename_channel.is_some());
    workspace_frame(&mut app, &ctx, now, vec![]);
    workspace_frame(
        &mut app,
        &ctx,
        now,
        vec![egui::Event::Text("Bass sculpture".into())],
    );
    workspace_frame(
        &mut app,
        &ctx,
        now,
        vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert_eq!(app.panes[0].channel_name(), "Bass sculpture");
    assert_eq!(
        app.panes[0].display_name(),
        format!("Bass sculpture · {}", app.panes[0].kind.label())
    );
    assert_eq!(app.panes[0].instance_id(), original);
    app.undo_edit(false);
    assert_eq!(app.panes[0].channel_name(), "");
    app.undo_edit(true);
    assert_eq!(app.panes[0].channel_name(), "Bass sculpture");
    let path = std::env::temp_dir().join(format!(
        "symphos-channel-names-{}.symphos",
        std::process::id()
    ));
    crate::project::Project::capture(app.workspace(&ctx))
        .save(&path)
        .unwrap();
    let mut reopened = super::app();
    reopened.open_project(&path);
    std::fs::remove_file(path).unwrap();
    assert_eq!(reopened.panes[0].instance_id(), original);
    assert_eq!(reopened.panes[0].channel_name(), "Bass sculpture");
    assert_eq!(
        reopened.panes[0].audio_input,
        crate::signals::audio::Connection::Input(route)
    );
    assert!(reopened.capture_scene().validate());
}

#[test]
fn modulation_creates_channels_from_the_strip_context_menu() {
    let mut app = app();
    let ctx = egui::Context::default();
    let now = Instant::now();
    app.toggle_signals();
    workspace_frame(&mut app, &ctx, now, vec![]);
    let out = workspace_frame(&mut app, &ctx, now, vec![]);
    assert!(!out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if ["+ LFO", "+ Audio response", "+ MIDI"].contains(&t.galley.job.text.as_str()))));
    let empty = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new("test-new-signal-space")))
        .unwrap()
        .center();
    for pressed in [true, false] {
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![
                egui::Event::PointerMoved(empty),
                egui::Event::PointerButton {
                    pos: empty,
                    button: egui::PointerButton::Secondary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
    let out = workspace_frame(&mut app, &ctx, now, vec![]);
    let pos = out
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.job.text == "New LFO" => {
                Some(t.pos + t.galley.size() * 0.5)
            }
            _ => None,
        })
        .unwrap();
    workspace_frame(
        &mut app,
        &ctx,
        now,
        vec![egui::Event::PointerMoved(pos), button(pos, true)],
    );
    workspace_frame(&mut app, &ctx, now, vec![button(pos, false)]);
    let panel = app.signal_ui.lock().unwrap();
    assert_eq!(panel.bank.channels.len(), 1);
    assert_eq!(panel.bank.channels[0].input, crate::signals::Input::Lfo);
}

#[test]
fn mixer_includes_new_and_existing_visualizers_and_inspects_layer_effects() {
    let mut app = app();
    app.panes[0].layer = Some(Layer {
        opacity: 0.42,
        ..Default::default()
    });
    app.open_mixer();
    let ids = app.open_panes();
    assert_eq!(layers::stack(&app.panes, &ids), ids);
    assert_eq!(app.panes[0].layer.unwrap().opacity, 0.42);
    assert!(!app.panes[1].layer.unwrap().visible);
    app.add_component(ModuleKind::Flux, 0, Edge::Right);
    let added = app.selected_pane;
    assert!(app.panes[added].layer.unwrap().visible);
    assert_eq!(layers::stack(&app.panes, &app.open_panes()).len(), 5);
    app.inspect_mix(Some(added));
    assert!(app.studio.mixer && app.studio.inspecting_mix);
    assert_eq!(app.studio.fx_target, Some(added));
    app.panes[added].layer.as_mut().unwrap().fx.bloom = 0.7;
    app.inspect_mix(None);
    assert!(app.studio.mixer && app.studio.inspecting_mix);
    assert_eq!(app.studio.fx_target, None);
    app.close_pane(added);
    assert_eq!(layers::stack(&app.panes, &app.open_panes()).len(), 4);
    assert!(app.capture_scene().validate());
}

#[test]
fn master_switch_mixer_faders_and_left_tools_work_together() {
    let mut app = app();
    app.output = crate::output::Window::new(None);
    app.toggle_layer(0);
    let ctx = egui::Context::default();
    let now = Instant::now();
    let click = |app: &mut SymphosApp, id: egui::Id| {
        workspace_frame(app, &ctx, now, vec![]);
        workspace_frame(app, &ctx, now, vec![]);
        let pos = ctx.data(|d| d.get_temp::<Rect>(id)).unwrap().center();
        workspace_frame(
            app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(pos), button(pos, true)],
        );
        workspace_frame(app, &ctx, now, vec![button(pos, false)]);
    };
    click(&mut app, egui::Id::new(("test-dock-toggle", "Mixer")));
    assert!(app.studio.mixer);
    click(&mut app, egui::Id::new("test-master-view"));
    assert!(app.studio.master_view);
    click(&mut app, egui::Id::new("test-master-view-restore"));
    assert!(!app.studio.master_view);
    click(&mut app, egui::Id::new("test-master-view"));
    assert!(app.studio.master_view);
    click(&mut app, egui::Id::new(("mix-fader", None::<usize>)));
    assert!((app.scene_macros.master.level - 0.5).abs() < 0.02);
    assert_eq!(app.panes[0].layer.unwrap().opacity, 1.);
    click(&mut app, egui::Id::new(("mix-fader", Some(0usize))));
    assert!((app.panes[0].layer.unwrap().opacity - 0.5).abs() < 0.02);
    app.manager.library_open = true;
    settle_drawers(&mut app, &ctx, now);
    click(&mut app, egui::Id::new("test-colors-tool"));
    assert!(app.manager.browser_tab == workspace_ui::BrowserTab::Colors);
    click(&mut app, egui::Id::new(("test-dock-toggle", "Scenes")));
    assert!(app.manager.browser_tab == workspace_ui::BrowserTab::Colors);
    assert!(app.studio.scenes && !app.studio.mixer && app.studio.master_view);
    let original = app.tiles.clone();
    app.studio.master_pane = Some(Edge::Right);
    app.studio.master_view = false;
    click(&mut app, egui::Id::new(("test-dock-toggle", "Signals")));
    assert_eq!(app.studio.master_pane, Some(Edge::Right));
    click(&mut app, egui::Id::new("test-close-master-pane"));
    assert!(app.studio.master_pane.is_none());
    assert_eq!(app.tiles, original);
    app.open_mixer();
    app.studio.master_view = true;
    app.scene_action(crate::scenes::Action::Duplicate);
    app.scene_macros.open = true;
    app.scene_action(crate::scenes::Action::Switch(1));
    app.scene_action(crate::scenes::Action::Switch(2));
    assert!(app.studio.mixer);
    app.toggle_macros();
    assert!(app.scene_macros.open && !app.studio.mixer);
}

#[test]
fn pane_audio_routes_independently_and_round_trips_with_the_project() {
    use crate::signals::{Processor, audio::Connection};
    let mut editor = app();
    let ctx = egui::Context::default();
    let now = Instant::now();
    editor.toggle_signals();
    let click = |app: &mut SymphosApp, pos| {
        workspace_frame(
            app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(pos), button(pos, true)],
        );
        workspace_frame(app, &ctx, now, vec![button(pos, false)]);
        workspace_frame(app, &ctx, now, vec![])
    };
    let rect = |id| ctx.data(|d| d.get_temp::<Rect>(id)).unwrap();
    let label = |out: &egui::FullOutput, name: &str| {
        out.shapes
            .iter()
            .rev()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text == name => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {name}"))
    };
    workspace_frame(&mut editor, &ctx, now, vec![]);
    workspace_frame(&mut editor, &ctx, now, vec![]);
    let empty = rect(egui::Id::new("test-new-signal-space")).center();
    for pressed in [true, false] {
        workspace_frame(
            &mut editor,
            &ctx,
            now,
            vec![
                egui::Event::PointerMoved(empty),
                egui::Event::PointerButton {
                    pos: empty,
                    button: egui::PointerButton::Secondary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
    let out = workspace_frame(&mut editor, &ctx, now, vec![]);
    click(&mut editor, label(&out, "New audio source"));
    let bass = editor.signal_ui.lock().unwrap().bank.audio_inputs[0].id;
    let out = click(
        &mut editor,
        rect(egui::Id::new(("test-source-response", bass))).center(),
    );
    click(&mut editor, label(&out, "Bass"));
    assert_eq!(editor.panes[1].audio_input, Connection::Main);
    let assign = |app: &mut SymphosApp, id, i| {
        click(
            app,
            rect(egui::Id::new(("test-source-routes", id))).center(),
        );
        click(
            app,
            rect(egui::Id::new(("test-source-destination", id, i))).center(),
        );
        workspace_frame(
            app,
            &ctx,
            now,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        workspace_frame(app, &ctx, now, vec![]);
    };
    assign(&mut editor, bass, 0usize);
    assign(&mut editor, bass, 1usize);
    assign(&mut editor, crate::signals::ui::MASTER_ID, 2usize);
    let path = std::env::temp_dir().join(format!("symphos-routing-{}.symphos", std::process::id()));
    crate::project::Project::capture(editor.workspace(&ctx))
        .save(&path)
        .unwrap();
    let mut reopened = app();
    reopened.open_project(&path);
    std::fs::remove_file(path).unwrap();
    assert!(reopened.capture_scene().validate());
    let bank = reopened.signal_ui.lock().unwrap().bank.clone();
    assert_eq!(bank.audio_inputs.len(), 1);
    let mut frame = crate::analysis::test_audio_frame(&[(60., 0.05), (5400., 0.45)]);
    frame.signals = Some(Processor::default().step(&bank, &frame, 0.1, true).into());
    for i in [0, 1] {
        assert_eq!(reopened.panes[i].audio_input, Connection::Input(bass));
        let low = reopened.panes[i].routed_frame(&frame);
        assert!(low.mix_rms > 0.01 && low.mix_rms < frame.mix_rms * 0.5);
    }
    assert_eq!(reopened.panes[2].routed_frame(&frame).mix_rms, 0.);
    assert_eq!(
        reopened.panes[3].routed_frame(&frame).mix_rms,
        frame.mix_rms
    );
}

#[test]
fn master_pane_drags_to_edges_and_resizes_outside_the_scene_tree() {
    let mut app = app();
    app.output = crate::output::Window::new(None);
    app.open_mixer();
    let original = app.tiles.clone();
    let ctx = egui::Context::default();
    let now = Instant::now();
    let drag = |app: &mut SymphosApp, from: Pos2, to: Pos2| {
        workspace_frame(
            app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(from), button(from, true)],
        );
        workspace_frame(
            app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(from.lerp(to, 0.5))],
        );
        workspace_frame(app, &ctx, now, vec![egui::Event::PointerMoved(to)]);
        workspace_frame(app, &ctx, now, vec![button(to, false)]);
        workspace_frame(app, &ctx, now, vec![]);
    };
    workspace_frame(&mut app, &ctx, now, vec![]);
    workspace_frame(&mut app, &ctx, now, vec![]);
    let canvas = || {
        ctx.data(|d| d.get_temp::<Rect>(egui::Id::new("test-studio-canvas")))
            .unwrap()
    };
    for edge in [Edge::Left, Edge::Top, Edge::Bottom, Edge::Right] {
        settle_drawers(&mut app, &ctx, now);
        let rect = canvas();
        let pos = match edge {
            Edge::Left => rect.left_center() + Vec2::X * 6.,
            Edge::Top => rect.center_top() + Vec2::Y * 6.,
            Edge::Bottom => rect.center_bottom() - Vec2::Y * 6.,
            Edge::Right => rect.right_center() - Vec2::X * 6.,
            Edge::Center => unreachable!(),
        };
        let start = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("test-mixer-title", None::<usize>))))
            .unwrap()
            .center();
        drag(&mut app, start, pos);
        assert_eq!(app.studio.master_pane, Some(edge));
    }
    let center = canvas().center();
    drag(&mut app, center, center + Vec2::X * 72.);
    assert!(app.studio.master_fraction > 0.55);
    assert_eq!(app.tiles, original);
}

#[test]
fn mixer_headers_reorder_layers_route_to_panes_and_select_master_properties() {
    let mut app = app();
    app.open_mixer();
    let ctx = egui::Context::default();
    let now = Instant::now();
    let title = |channel| {
        ctx.data(|d| d.get_temp::<Rect>(egui::Id::new(("test-mixer-title", channel))))
            .unwrap()
    };
    let render = |app: &mut SymphosApp| {
        workspace_frame(app, &ctx, now, vec![]);
        workspace_frame(app, &ctx, now, vec![]);
    };
    let drag = |app: &mut SymphosApp, from: Pos2, to: Pos2| {
        workspace_frame(
            app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(from), button(from, true)],
        );
        workspace_frame(
            app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(from.lerp(to, 0.5))],
        );
        workspace_frame(app, &ctx, now, vec![egui::Event::PointerMoved(to)]);
        workspace_frame(app, &ctx, now, vec![button(to, false)]);
        render(app);
    };
    render(&mut app);
    let original = app.tiles.clone();
    let ids = app.open_panes();
    let a = title(Some(0usize));
    let b = title(Some(1usize));
    let master = title(None);
    assert!(master.left() > b.right());
    drag(&mut app, a.center(), b.right_center() - Vec2::X * 8.);
    let order = layers::stack(&app.panes, &app.open_panes());
    assert_eq!(order, vec![1, 0, 2, 3]);
    assert_eq!(app.tiles, original);
    assert_eq!(title(None), master);
    let target = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("test-pane-canvas", 2usize))))
        .unwrap()
        .center();
    drag(&mut app, title(Some(1)).center(), target);
    assert_eq!(app.pane_content(2), pane_menu::PaneContent::Visualizer(1));
    assert_eq!(order, layers::stack(&app.panes, &app.open_panes()));
    assert_eq!(ids, app.open_panes());
    let master_position = title(None).center();
    workspace_frame(
        &mut app,
        &ctx,
        now,
        vec![
            egui::Event::PointerMoved(master_position),
            button(master_position, true),
        ],
    );
    workspace_frame(&mut app, &ctx, now, vec![button(master_position, false)]);
    render(&mut app);
    assert!(app.studio.inspecting_mix && app.studio.fx_target.is_none() && app.sidebar_open);
    let out = workspace_frame(&mut app, &ctx, now, vec![]);
    let has = |label| {
        out.shapes
            .iter()
            .any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text==label))
    };
    for label in ["Resolution", "Frame rate", "+ Add effect…", "Effects"] {
        assert!(has(label), "missing {label}");
    }
    app.scene_macros.master.fx.add(layers::EffectKind::Bloom);
    render(&mut app);
    let out = workspace_frame(&mut app, &ctx, now, vec![]);
    assert!(
        out.shapes
            .iter()
            .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == "Bloom"))
    );
    assert!(
        ctx.data(|d| d.get_temp::<Rect>(egui::Id::new(("test-dock-toggle", "Effects"))))
            .is_none()
    );
}

#[test]
fn mixer_track_colors_use_macro_palette_and_survive_reorder_and_save() {
    let mut app = app();
    app.open_mixer();
    let ctx = egui::Context::default();
    let now = Instant::now();
    let render = |app: &mut SymphosApp| workspace_frame(app, &ctx, now, vec![]);
    let menu = |app: &mut SymphosApp, channel| {
        render(app);
        let pos = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("test-mixer-title", channel))))
            .unwrap()
            .center();
        for pressed in [true, false] {
            workspace_frame(
                app,
                &ctx,
                now,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Secondary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
        render(app);
        render(app)
    };
    let click = |app: &mut SymphosApp, pos| {
        workspace_frame(
            app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(pos), button(pos, true)],
        );
        workspace_frame(app, &ctx, now, vec![button(pos, false)]);
        render(app)
    };
    for (channel, rgb) in [(Some(0usize), [255, 148, 166]), (None, [255, 165, 41])] {
        let out = menu(&mut app, channel);
        assert!(out.shapes.iter().any(
            |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == "Channel color")
        ));
        let color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        let position = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("channel-swatch", rgb))))
            .expect("shared macro palette swatch")
            .center();
        let out = click(&mut app, position);
        let selected = channel.map_or(app.scene_macros.master.color, |i| {
            app.panes[i].layer.unwrap().color
        });
        assert_eq!(selected, Some(rgb));
        let title = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("test-mixer-title", channel))))
            .unwrap();
        assert!(out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Rect(rect) if rect.rect == title && rect.fill == color)));
    }
    assert_eq!(app.panes[1].layer.unwrap().color, None);
    let mut stack = layers::stack(&app.panes, &app.open_panes());
    stack.reverse();
    app.order_layers(&stack);
    assert_eq!(app.panes[0].layer.unwrap().color, Some([255, 148, 166]));
    app.scene_macros.capture_mix(0, &app.panes);
    app.scene_macros.master.color = Some([0, 0, 0]);
    app.scene_macros.recall_mix(0, &mut app.panes);
    assert_eq!(app.scene_macros.master.color, Some([0, 0, 0]));
    let encoded = serde_json::to_vec(&app.capture_scene()).unwrap();
    let decoded: crate::project::SceneState = serde_json::from_slice(&encoded).unwrap();
    assert!(decoded.validate());
    assert_eq!(decoded.panes[0].layer.unwrap().color, Some([255, 148, 166]));
    assert_eq!(decoded.macros.unwrap().master.color, Some([0, 0, 0]));
    let out = menu(&mut app, Some(0usize));
    let automatic = out
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.job.text == "Automatic color" => {
                Some(t.pos + t.galley.size() * 0.5)
            }
            _ => None,
        })
        .unwrap();
    click(&mut app, automatic);
    assert_eq!(app.panes[0].layer.unwrap().color, None);
    app.undo_edit(false);
    assert_eq!(app.panes[0].layer.unwrap().color, Some([255, 148, 166]));
}

#[test]
fn instrument_step_is_local_and_scene_grid_recalls_the_whole_performance() {
    let mut app = app();
    app.scenes = crate::scenes::Book::new(app.capture_scene());
    app.scene_library_command(crate::scenes::library::Command::Factory(0));
    let active = app.scenes.active_scene;
    let kind = app.panes[0].kind;
    app.add_component(kind, 0, Edge::Right);
    app.selected_pane = 0;
    app.panes[0].rename_channel("Lead");
    app.panes[0].layer = Some(Layer {
        opacity: 0.37,
        ..Default::default()
    });
    app.panes[0].audio_input = input_routing::add_route(
        &mut app.signal_ui.lock().unwrap().bank,
        "Low end",
        crate::signals::inserts::Effect::LowPass { hz: 160. },
    )
    .unwrap();
    let ctx = egui::Context::default();
    let now = Instant::now();
    let click = |app: &mut SymphosApp, id: egui::Id| {
        workspace_frame(app, &ctx, now, vec![]);
        workspace_frame(app, &ctx, now, vec![]);
        let pos = ctx.data(|d| d.get_temp::<Rect>(id)).unwrap().center();
        workspace_frame(
            app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(pos), button(pos, true)],
        );
        workspace_frame(app, &ctx, now, vec![button(pos, false)]);
    };
    workspace_frame(&mut app, &ctx, now, vec![]);
    let before = app.capture_scene();
    assert!(app.scene_macros.slots[0].parameter.is_some());
    app.manager.library_open = true;
    settle_drawers(&mut app, &ctx, now);
    click(&mut app, egui::Id::new(("instrument-step", 1isize)));
    app.manager.library_open = false;
    assert_eq!(app.scenes.active_scene, active);
    let after = app.capture_scene();
    assert!(before.panes[0].settings != after.panes[0].settings);
    assert_eq!(before.panes[0].instance_id, after.panes[0].instance_id);
    assert_eq!(app.panes[0].channel_name(), "Lead");
    assert!(before.panes[0].audio_input == after.panes[0].audio_input);
    assert!(before.panes[0].layer == after.panes[0].layer);
    assert!(before.panes[1] == after.panes[1]);
    assert!(
        before.layout == after.layout
            && before.macros == after.macros
            && before.signals == after.signals
    );
    click(&mut app, egui::Id::new(("test-dock-toggle", "Scenes")));
    assert!(app.studio.scenes);
    let frame = workspace_frame(&mut app, &ctx, now, vec![]);
    assert!(!frame.shapes.iter().any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text == "+ Map parameter" || t.galley.job.text == "Connect…")));
    click(&mut app, egui::Id::new(("launch-rect", 1u64)));
    assert!(matches!(
        app.pending_scene,
        Some(crate::scenes::Action::Switch(1))
    ));
    let launch = app.pending_scene.take().unwrap();
    app.scene_action(launch);
    assert!(app.studio.scenes && !app.scene_macros.open);
    assert_eq!(app.scenes.active_scene, 1);
    app.scene_action(crate::scenes::Action::Switch(active));
    assert_eq!(app.panes[0].channel_name(), "Lead");
    assert!(app.capture_scene().panes[0].settings == after.panes[0].settings);
    assert!(app.scene_macros.slots[0].parameter.is_some());
}
