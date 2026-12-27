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
        solo: true,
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
    assert!(reopened.panes[2].layer.unwrap().solo);
    reopened.remove_instrument(0);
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
    reopened.remove_instrument(2);
    assert!(reopened.scene_macros.snapshots.looks[0].is_none());
    assert!(reopened.capture_scene().validate());
}

#[test]
fn export_tracks_instances_and_keeps_audience_routing_independent() {
    let mut app = app();
    app.output = crate::output::Window::new(None);
    app.output.follow = false;
    app.output.select_default(Some(&app.panes[0]));
    let ids = app.open_panes();
    assert_eq!(app.export_sources(&ids), (ids.clone(), None));
    assert!(app.panes.iter().all(|p| p.layer.is_none()));
    app.panes[1] = ModulePane::new(app.panes[0].kind);
    app.panes[0].layer = Some(Layer::default());
    assert_eq!(app.export_sources(&ids), (vec![0], None));
    app.recording.source = Some(app.panes[1].instance_id().to_owned());
    assert_eq!(app.export_sources(&ids), (vec![], Some(1)));
    assert_eq!(app.output.current_source(&app.panes, &ids), Some(0));
    app.panes.swap(0, 1);
    assert_eq!(app.export_sources(&ids), (vec![], Some(0)));
    assert_eq!(app.output.current_source(&app.panes, &ids), Some(1));
    app.remove_instrument(0);
    app.render_outputs(
        &egui::Context::default(),
        &crate::analysis::test_audio_frame(&[]),
    );
    assert!(app.recording.source.is_none());
    assert!(!app.output.follow);
    assert_eq!(app.export_sources(&app.open_panes()), (vec![1], None));
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "requires Metal and AVFoundation"]
fn record_single_pane_uhd_and_custom_size() {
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
    app.recording = crate::recording::Recorder::new(Some(state.clone()));
    app.ensure_mix_layers();
    app.panes[1].layer.as_mut().unwrap().visible = false;
    app.scene_macros.master.level = 0.;
    let ctx = egui::Context::default();
    let frame = crate::analysis::test_audio_frame(&[(80., 0.32), (440., 0.18)]);
    app.status = AudioStatus::Streaming;
    app.panes[1].ingest_input(&[], &frame);
    app.show_output_properties(&ctx, OutputPanel::Export);
    for size in [[3840, 2160], [4096, 2160], [1234, 678]] {
        let name = format!("symphos-pane-{}-{}", size[0], std::process::id());
        let path = std::env::temp_dir().join(format!("{name}.mp4"));
        app.recording
            .set_test_destination(std::env::temp_dir(), name);
        app.recording.set_test_size(size);
        app.recording.source = Some(app.panes[1].instance_id().to_string());
        let tick = |app: &mut SymphosApp| {
            app.recording.poll();
            ctx.run_ui(Default::default(), |ui| {
                app.render_outputs(ui.ctx(), &frame)
            })
            .textures_delta
            .clear();
        };
        tick(&mut app);
        assert!(app.recording.has_pane(app.panes[1].instance_id()));
        assert!(!app.recording.has_pane(app.panes[0].instance_id()));
        app.recording.toggle_capture(48000);
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut started = None;
        while app.recording.busy() {
            assert!(Instant::now() < deadline);
            tick(&mut app);
            if let Some((_, dims)) = app.recording.preview() {
                assert_eq!(dims, size);
                assert!(app.recording.has_pane(app.panes[1].instance_id()));
                assert!(!app.recording.has_pane(app.panes[0].instance_id()));
                if started.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(450) {
                    if size[0] == 1234 {
                        app.remove_instrument(1);
                        tick(&mut app);
                        assert!(!app.recording.active() && app.recording.source.is_none());
                    } else {
                        app.recording.stop();
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        assert!(started.is_some());
        assert!(path.metadata().unwrap().len() > 1000);
        eprintln!("Pane recording: {}", path.display());
    }
    assert!(block_on(scope.pop()).is_none());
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
    app.studio.session.open = true;
    click(
        &mut app,
        egui::Id::new(("output-properties", OutputPanel::Export)),
    );
    assert!(
        app.output_properties_visible(&ctx) && app.studio.session.open && app.manager.library_open
    );
    assert_eq!(app.studio.output_panel, Some(OutputPanel::Export));
    settle_drawers(&mut app, &ctx, now);
    let export = workspace_frame(&mut app, &ctx, now, vec![]);
    let has = |label| {
        export
            .shapes
            .iter()
            .any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text==label))
    };
    assert!(has("Video") && has("Encoding") && has("Source"));
    assert!(!has("External display") && !has("Follow active scene") && !has("Video codec"));
    let record = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new("test-export-transport")))
        .unwrap();
    assert!(ctx.content_rect().contains_rect(record) && record.top() < workspace_ui::NAV_HEIGHT);
    assert!(
        ctx.data(|d| d.get_temp::<Rect>(egui::Id::new(("test-dock-toggle", "Export"))))
            .is_none()
    );
    click(&mut app, egui::Id::new(("test-dock-toggle", "Macros")));
    assert!(app.scene_macros.open && app.output_properties_visible(&ctx));
    click(
        &mut app,
        egui::Id::new(("output-properties", OutputPanel::Display)),
    );
    assert_eq!(app.studio.output_panel, Some(OutputPanel::Display));
    assert!(app.scene_macros.open && !app.output.is_open());
    settle_drawers(&mut app, &ctx, now);
    let display = workspace_frame(&mut app, &ctx, now, vec![]);
    for label in [
        "External display",
        "Resolution",
        "Frame rate",
        "Follow active scene",
        "Open output",
    ] {
        assert!(
            display
                .shapes
                .iter()
                .any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text==label)),
            "missing {label}"
        );
    }
    app.inspect_panel(0);
    assert!(app.studio.output_panel.is_none());
    app.toggle_signals();
    app.menu_action(&ctx, crate::project_menu::Action::Recording);
    assert!(app.signal_ui.lock().unwrap().show_signals);
    assert_eq!(app.studio.output_panel, Some(OutputPanel::Export));
}

#[test]
#[ignore = "requires Metal or Vulkan to render the editor and both previews"]
fn render_export_editor() {
    render_studio("export", workspace_ui::BrowserTab::Visualizers);
    render_studio("display", workspace_ui::BrowserTab::Visualizers);
}

#[test]
#[ignore = "requires Metal or Vulkan"]
fn render_scene_clips() {
    for name in [
        "scenes",
        "scenes-live",
        "scenes-text",
        "scenes-tall",
        "scenes-hidden",
        "scenes-empty",
    ] {
        render_studio(name, workspace_ui::BrowserTab::Visualizers);
    }
}

#[test]
#[ignore = "requires Metal or Vulkan"]
fn render_midi_map_mode() {
    render_studio("scenes-midi", workspace_ui::BrowserTab::Visualizers);
}

#[test]
#[ignore = "requires Metal or Vulkan"]
fn render_linked_macros() {
    render_studio("linked-macros", workspace_ui::BrowserTab::Visualizers);
}

#[test]
#[ignore = "requires Metal or Vulkan"]
fn render_transport_dropdown() {
    render_studio("browser-clock", workspace_ui::BrowserTab::Visualizers);
}

#[test]
#[ignore = "requires Metal or Vulkan"]
fn render_gapless_browser_and_inspector() {
    render_studio("browser-flat", workspace_ui::BrowserTab::Visualizers);
    render_studio("waterfall-inspector", workspace_ui::BrowserTab::Visualizers);
    render_studio("project-dialog", workspace_ui::BrowserTab::Projects);
}

#[test]
#[ignore = "requires Metal or Vulkan"]
fn render_mixer_editor() {
    render_studio("browser", workspace_ui::BrowserTab::Visualizers);
    render_studio("browser-canvas", workspace_ui::BrowserTab::Visualizers);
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
    if name.starts_with("scenes") || name == "linked-macros" {
        app.manager.library_open = false;
        app.scenes = crate::scenes::Book::new(app.capture_scene());
        app.toggle_session();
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
            for part in [
                crate::signals::stems::Part::Snare,
                crate::signals::stems::Part::Vocals,
            ] {
                panel
                    .bank
                    .add_part(part, crate::signals::audio::Connection::Main)
                    .unwrap();
            }
            panel.bank.channels.last_mut().unwrap().full_audio = true;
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
    } else if matches!(
        name,
        "browser" | "browser-canvas" | "browser-flat" | "browser-clock"
    ) {
        app.appearance.show_panel_gaps = name != "browser-flat";
        app.scene_macros.open = false;
        app.theme = crate::theme::ThemeChoice::Live.resolve(&app.theme);
        app.manager.reveal_instrument(ModuleKind::Spectrum);
    } else if matches!(name, "export" | "display") {
        app.manager.library_open = false;
        app.studio.session.open = true;
        app.studio.output_panel = Some(if name == "export" {
            OutputPanel::Export
        } else {
            OutputPanel::Display
        });
    } else {
        app.open_mixer();
        app.studio.master_view = !name.starts_with("scenes");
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
    if matches!(name, "waterfall-inspector" | "project-dialog") {
        app.studio.inspecting_mix = false;
        app.studio.master_view = false;
        app.studio.session.open = false;
        app.scene_macros.open = false;
        app.selected_pane = 0;
        app.panes[0] = ModulePane::new(ModuleKind::Waterfall);
        app.panes[0].select_inspector_section(crate::modules::SettingsSection::Appearance);
        app.sidebar_width = 350.;
        if name == "project-dialog" {
            app.project_dialog.pending = Some(crate::project::Replacement::New(
                crate::project::Template::Empty,
            ));
        }
    }
    if name == "browser-flat" {
        app.tiles = Some(Tile::split(
            Axis::Vertical,
            0.5,
            Tile::Pane(1),
            Tile::Pane(0),
        ));
        app.selected_pane = 1;
        app.panes[1].select_inspector_section(crate::modules::SettingsSection::Appearance);
    }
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
        app.studio.instrument_macros = true;
        app.scene_macros.slots = Default::default();
        for i in app.open_panes() {
            app.scene_macros.add_starters(&app.panes, i);
        }
        if !app.scene_macros.open {
            app.toggle_macros();
        }
        app.dock_height = 320.;
    }
    if name.starts_with("scenes") || name == "linked-macros" {
        let look = app.scenes.scenes[3].clone();
        app.scenes.active_scene = look.id;
        app.apply_scene(look.state);
        if name == "linked-macros" {
            app.toggle_macros();
            app.inspecting_macro = Some(0);
            *app.scene_macros.project = app.scene_macros.slots.clone();
            let slots = &mut app.scene_macros.project;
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
        if name.starts_with("scenes") {
            use crate::scenes::library::GridView;
            app.ensure_launcher();
            app.scene_action(crate::scenes::Action::Row(0));
            app.scene_action(crate::scenes::Action::Launch(1));
            for (row, name, color) in [
                (0, "Intro", Some([98, 192, 171])),
                (1, "Verse", Some([96, 150, 220])),
                (2, "Instrumental break", Some([87, 53, 116])),
                (3, "Chorus", None),
                (7, "Outro", Some([244, 164, 103])),
            ] {
                app.scene_action(crate::scenes::Action::RenameRow(row, name.into()));
                app.scene_action(crate::scenes::Action::RowColor(row, color));
            }
            app.sidebar_width = 310.;
            app.scenes.current_mut().unwrap().fade_seconds = Some(0.5);
            app.scene_library.ensure_loaded(&app.storage.dir);
            if name == "scenes-midi" {
                if !app.studio.remote.active {
                    app.toggle_midi_map(&ctx);
                }
                app.scenes.remote = crate::midi::remote::grid_assignments(
                    crate::midi::Binding {
                        port: Some(crate::midi::VIRTUAL_PORT),
                        channel: Some(1),
                        number: Some(11),
                        message: crate::midi::Message::NoteVelocity,
                    },
                    10,
                    true,
                )
                .unwrap();
                app.scenes
                    .launcher
                    .as_mut()
                    .unwrap()
                    .clip_mut(1)
                    .unwrap()
                    .launch
                    .follow = Some(Default::default());
            }
            app.studio.session.scenes = name != "scenes-hidden";
            if name == "scenes-tall" {
                app.dock_height = 530.;
                app.ensure_mix_layers();
                let layer = app.panes[0].layer.as_mut().unwrap();
                layer.visible = false;
                layer.opacity = 0.28;
                let layer = app.panes[1].layer.as_mut().unwrap();
                layer.solo = true;
                layer.opacity = 0.79;
            }
            if name == "scenes-empty" {
                app.tiles = None;
                app.panes.truncate(1);
                app.panes[0].layer = None;
                app.selected_pane = 0;
                app.scenes = crate::scenes::Book::new(app.capture_scene());
                app.appearance.show_panel_gaps = false;
            }
            app.scene_library.view = match name {
                "scenes-live" => GridView::Live,
                "scenes-text" | "scenes-tall" | "scenes-empty" => GridView::Text,
                _ => GridView::Thumbnails,
            };
        }
        if matches!(name, "export" | "display") {
            app.sidebar_width = if size[0] >= 1200 { 352. } else { 236. };
        }
        app.sidebar_open =
            size[0] >= 1200 || matches!(name, "linked-macros" | "export" | "display");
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
                    events: if name == "browser-clock" {
                        let pos = Pos2::new(70., workspace_ui::NAV_HEIGHT / 2.);
                        match tick {
                            1 => vec![egui::Event::PointerMoved(pos)],
                            2 => vec![button(pos, true)],
                            3 => vec![button(pos, false)],
                            _ => vec![],
                        }
                    } else {
                        vec![]
                    },
                    ..Default::default()
                },
                |ui| {
                    ui.painter()
                        .rect_filled(ui.max_rect(), 0., app.theme.background);
                    app.render_outputs(ui.ctx(), &frame);
                    let rect = ui.available_rect_before_wrap();
                    app.workspace_view(ui, rect, &frame, Instant::now());
                    if name == "project-dialog" {
                        app.project_controls(ui.ctx());
                    }
                    if app.settings_window.open {
                        app.show_settings(ui.ctx(), &frame);
                    }
                },
            );
            paint_editor(&state, &ctx, &screen, &view, out);
        }
        if name == "scenes-live" {
            assert!(
                app.scene_library.images.keys().all(|id| app
                    .scenes
                    .launcher
                    .as_ref()
                    .unwrap()
                    .clip(*id)
                    .is_some())
            );
            assert!((2..=5).contains(&app.scene_library.images.len()));
        }
        if name == "export" {
            let record = ctx
                .data(|d| d.get_temp::<Rect>(egui::Id::new("test-export-transport")))
                .unwrap();
            assert!(ctx.content_rect().contains_rect(record));
        } else if app.studio.session.mixer_visible() {
            let master = ctx
                .data(|d| d.get_temp::<Rect>(egui::Id::new(("mix-fader", None::<usize>))))
                .unwrap();
            assert!(
                master.is_positive() && ctx.content_rect().contains_rect(master),
                "{master:?}"
            );
        }
        save_editor_image(name, &state, &texture);
    }
    assert!(block_on(scope.pop()).is_none());
}

fn save_editor_image(
    name: &str,
    state: &eframe::egui_wgpu::RenderState,
    texture: &eframe::egui_wgpu::wgpu::Texture,
) {
    use eframe::egui_wgpu::wgpu;
    let device = &state.device;
    let extent = texture.size();
    let size = [extent.width, extent.height];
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
    app.scenes.current_mut().unwrap().fade_seconds = Some(0.);
    app.scene_action(crate::scenes::Action::Duplicate);
    app.scenes.current_mut().unwrap().fade_seconds = Some(0.6);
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
    assert_eq!(app.studio.output_panel, Some(OutputPanel::Export));
    let name = format!("Symphos test {}", std::process::id());
    let path = std::env::temp_dir().join(format!("{name}.mp4"));
    app.recording
        .set_test_destination(std::env::temp_dir(), name);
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
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    // Start via the top bar while the inspector is hidden, as in performance.
    app.sidebar_open = false;
    let mut events = vec![];
    for attempt in 0..3 {
        let out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1300., 820.))),
                events: std::mem::take(&mut events),
                ..Default::default()
            },
            |ui| {
                let rect = ui.available_rect_before_wrap();
                let frame = AnalysisFrame {
                    sample_rate: 48000,
                    ..Default::default()
                };
                app.workspace_view(ui, rect, &frame, Instant::now());
            },
        );
        paint_editor(&state, &ctx, &screen, &view, out);
        let pos = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new("test-export-transport")))
            .unwrap()
            .center();
        events = vec![egui::Event::PointerMoved(pos), button(pos, attempt == 0)];
    }
    assert!(!app.sidebar_open);
    app.show_output_properties(&ctx, OutputPanel::Export);
    assert!(app.recording.badge().unwrap().0.starts_with("Preparing"));
    let record_pos = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new("test-export-transport")))
        .unwrap()
        .center();
    let mut captured_ui = false;
    events.clear();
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
                events: std::mem::take(&mut events),
                ..Default::default()
            },
            |ui| {
                app.render_outputs(ui.ctx(), &snapshot);
                let rect = ui.available_rect_before_wrap();
                app.workspace_view(ui, rect, &snapshot, now);
            },
        );
        paint_editor(&state, &ctx, &screen, &view, out);
        if step == 4 {
            assert!(app.recording.badge().unwrap().0.starts_with("Saving"));
            step += 1;
        }
        if app.recording.preview().is_some() {
            let origin = *start.get_or_insert_with(Instant::now);
            let seconds = origin.elapsed().as_secs_f64();
            if seconds >= 1.0 && step == 0 {
                app.toggle_macros();
                assert!(app.output_properties_visible(&ctx));
                app.sidebar_open = false;
                app.scene_action(crate::scenes::Action::Switch(2));
                assert_eq!(layers::stack(&app.panes, &app.open_panes()), [0, 1]);
                step += 1;
            } else if seconds >= 2.0 && step == 1 {
                app.scene_action(crate::scenes::Action::Switch(1));
                assert!(app.panes[0].featured);
                step += 1;
            } else if seconds >= 2.5 && step == 2 && !app.sidebar_open {
                app.show_output_properties(&ctx, OutputPanel::Export);
            } else if seconds >= 2.8 && step == 2 && !captured_ui {
                assert!(app.recording.badge().unwrap().0.starts_with("REC"));
                save_editor_image("export-recording", &state, &texture);
                captured_ui = true;
            } else if seconds >= 3.0 && step == 2 {
                assert!(app.menu_item_state(&ctx, Action::ToggleRecording).enabled);
                // Stop at the exact same position after switching panels and scenes.
                events = vec![
                    egui::Event::PointerMoved(record_pos),
                    button(record_pos, true),
                ];
                step += 1;
            } else if step == 3 {
                events = vec![button(record_pos, false)];
                step += 1;
            }
            let next = origin + Duration::from_secs_f64(((seconds * 120.).floor() + 1.) / 120.);
            std::thread::sleep(next.saturating_duration_since(Instant::now()));
        } else {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    assert_eq!(step, 5);
    assert!(captured_ui);
    assert_eq!(app.studio.output_panel, Some(OutputPanel::Export));
    assert_eq!(
        app.recording.completion_badge(&app.theme).unwrap().0,
        "Saved"
    );
    save_editor_image("export-saved", &state, &texture);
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
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("scene-track", 0usize))))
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
            egui::Shape::Text(t) if t.galley.job.text == "Rename track" => {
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
    let rename = app.pending_scene.take().unwrap();
    app.scene_action(rename);
    assert!(app.scene_library.editing_name());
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
    let save = app.pending_scene.take().unwrap();
    app.scene_action(save);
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
    assert!(app.studio.session.mixer_visible() && app.studio.inspecting_mix);
    assert_eq!(app.studio.fx_target, Some(added));
    app.panes[added].layer.as_mut().unwrap().fx.bloom = 0.7;
    app.inspect_mix(None);
    assert!(app.studio.session.mixer_visible() && app.studio.inspecting_mix);
    assert_eq!(app.studio.fx_target, None);
    app.remove_instrument(added);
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
    click(&mut app, egui::Id::new(("test-dock-toggle", "Session")));
    assert!(app.studio.session.mixer_visible());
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
    click(&mut app, egui::Id::new(("session-section", "Mixer")));
    assert!(app.manager.browser_tab == workspace_ui::BrowserTab::Colors);
    assert!(
        app.studio.session.scenes_visible()
            && !app.studio.session.mixer_visible()
            && app.studio.master_view
    );
    let original = app.tiles.clone();
    app.studio.master_pane = Some(Edge::Right);
    app.studio.master_view = false;
    click(&mut app, egui::Id::new(("test-dock-toggle", "Signals")));
    assert_eq!(app.studio.master_pane, Some(Edge::Right));
    let button_rect = |key| {
        ctx.data(|d| d.get_temp::<Rect>(egui::Id::new(key)))
            .unwrap()
    };
    let monitor = button_rect("test-master-monitor");
    let close = button_rect("test-close-master-pane");
    let expand = button_rect("test-master-expand");
    assert_eq!(close.size(), Vec2::splat(24.));
    assert_eq!(expand.size(), close.size());
    assert_eq!(close.top(), monitor.top() + 8.);
    assert_eq!(close.center().y, expand.center().y);
    assert_eq!(close.left() - expand.right(), 6.);
    click(&mut app, egui::Id::new("test-master-expand"));
    assert!(app.studio.master_view);
    workspace_frame(&mut app, &ctx, now, vec![]);
    assert_eq!(button_rect("test-master-view-restore").size(), close.size());
    let press = |app: &mut SymphosApp, key| {
        for pressed in [true, false] {
            workspace_frame(
                app,
                &ctx,
                now,
                vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        }
    };
    press(&mut app, egui::Key::F);
    assert!(!app.studio.master_view);
    assert!(ctx.memory(|m| m.has_focus(crate::app::master_pane::monitor_focus())));
    press(&mut app, egui::Key::F);
    assert!(app.studio.master_view);
    press(&mut app, egui::Key::Escape);
    assert!(!app.studio.master_view);
    click(&mut app, egui::Id::new("test-close-master-pane"));
    assert!(app.studio.master_pane.is_none());
    assert_eq!(app.tiles, original);
    app.open_mixer();
    app.studio.master_view = true;
    app.scene_action(crate::scenes::Action::Duplicate);
    app.scene_macros.open = true;
    app.scene_action(crate::scenes::Action::Switch(1));
    app.scene_action(crate::scenes::Action::Switch(2));
    assert!(app.studio.session.mixer_visible());
    app.toggle_macros();
    assert!(app.scene_macros.open && !app.studio.session.mixer_visible());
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
fn master_fills_canvas_when_last_pane_closes_and_restores_split() {
    let mut app = clip_app();
    app.studio.master_pane = Some(Edge::Right);
    app.studio.master_fraction = 0.35;
    let ctx = egui::Context::default();
    let now = Instant::now();
    let rect = |id: &str| ctx.data(|d| d.get_temp::<Rect>(egui::Id::new(id))).unwrap();
    for gaps in [true, false] {
        app.appearance.show_panel_gaps = gaps;
        settle_drawers(&mut app, &ctx, now);
        let split = rect("test-master-monitor");
        assert!(split.width() < rect("test-studio-canvas").width());
        app.close_pane(0);
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        assert_eq!(rect("test-master-monitor"), rect("test-studio-canvas"));
        assert!(!out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text.contains("Select a track in Session"))));
        assert!(app.scenes.launcher.as_ref().unwrap().playing(1));
        app.scene_action(crate::scenes::Action::SelectTrack(0));
        workspace_frame(&mut app, &ctx, now, vec![]);
        assert_eq!(rect("test-master-monitor"), split);
    }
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
            .data(|d| d.get_temp::<Rect>(egui::Id::new("scene-master-header")))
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
    let title = |column: Option<usize>| {
        let id = column.map_or_else(
            || egui::Id::new("scene-master-header"),
            |c| egui::Id::new(("scene-track", c)),
        );
        ctx.data(|d| d.get_temp::<Rect>(id)).unwrap()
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
        if let Some(action) = app.pending_scene.take() {
            app.scene_action(action);
        }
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
    drag(&mut app, title(Some(0)).center(), target);
    assert_eq!(app.pane_content(2), pane_menu::PaneContent::Visualizer(1));
    assert_eq!(order, layers::stack(&app.panes, &app.open_panes()));
    assert_eq!(ids, app.open_panes());
    app.sidebar_open = true;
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
    let master_action = app.pending_scene.take().unwrap();
    app.scene_action(master_action);
    render(&mut app);
    assert!(app.studio.inspecting_mix && app.studio.fx_target.is_none() && app.sidebar_open);
    let out = workspace_frame(&mut app, &ctx, now, vec![]);
    let has = |label| {
        out.shapes
            .iter()
            .any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text==label))
    };
    for label in [
        "External display settings…",
        "Master level",
        "+ Add effect…",
        "Effects",
    ] {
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
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("mix-fader", channel))))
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
            .data(|d| {
                d.get_temp::<Rect>(channel.map_or_else(
                    || egui::Id::new("scene-master-header"),
                    |c| egui::Id::new(("scene-track", c)),
                ))
            })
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
fn instrument_step_and_clip_launch_are_local() {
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
    click(&mut app, egui::Id::new(("test-dock-toggle", "Session")));
    assert!(app.studio.session.scenes_visible());
    let frame = workspace_frame(&mut app, &ctx, now, vec![]);
    assert!(!frame.shapes.iter().any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text == "+ Map parameter" || t.galley.job.text == "Connect…")));
    click(&mut app, egui::Id::new(("launch-rect", 1u64)));
    assert!(matches!(
        app.pending_scene,
        Some(crate::scenes::Action::Launch(1))
    ));
    let launch = app.pending_scene.take().unwrap();
    app.scene_action(launch);
    assert!(app.studio.session.scenes_visible() && !app.scene_macros.open);
    assert_eq!(app.scenes.active_scene, active);
    assert_eq!(app.open_panes().len(), 2);
    assert_eq!(app.tiles, before.layout);
    assert_eq!(app.panes[0].channel_name(), "Lead");
    assert!(app.capture_scene().panes[0].settings == after.panes[0].settings);
    assert!(app.scene_macros.slots[0].parameter.is_some());
}

#[test]
fn scene_clip_drag_round_trip_preserves_the_instrument_and_leaves_the_mix_playing() {
    use crate::scenes::Action;
    let mut app = app();
    let ctx = egui::Context::default();
    let now = Instant::now();
    app.manager.library_open = false;
    app.sidebar_open = false;
    app.panes[1].rename_channel("Lead");
    app.panes[1].layer = Some(Layer {
        opacity: 0.35,
        ..Default::default()
    });
    app.panes[1].audio_input = input_routing::add_route(
        &mut app.signal_ui.lock().unwrap().bank,
        "Bass",
        crate::signals::inserts::Effect::LowPass { hz: 150. },
    )
    .unwrap();
    app.scene_macros.add_starters(&app.panes, 1);
    app.scenes = crate::scenes::Book::new(app.capture_scene());
    app.toggle_session();
    settle_drawers(&mut app, &ctx, now);
    let center = |id: egui::Id| ctx.data(|d| d.get_temp::<Rect>(id)).unwrap().center();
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
        let action = app.pending_scene.take().expect("drop handled");
        app.scene_action(action);
        workspace_frame(app, &ctx, now, vec![]);
    };
    let before = app.capture_scene();
    use crate::scenes::launcher::cell;
    let column = app
        .scenes
        .launcher
        .as_ref()
        .unwrap()
        .column(app.panes[1].instance_id())
        .unwrap();
    let slot = cell(column, 1);
    let target = center(egui::Id::new(("scene-slot", cell((column + 1) % 2, 1))));
    drag(
        &mut app,
        center(egui::Id::new(("scene-grip", 1usize))),
        target,
    );
    let saved = app.scenes.launcher.as_ref().unwrap().at_slot(slot).unwrap();
    assert_eq!(saved.name, "Scene 2");
    assert_eq!(saved.state.panes[0].kind, before.panes[1].kind);
    assert!(
        saved
            .state
            .macros
            .as_ref()
            .unwrap()
            .all_slots()
            .any(|s| s.parameter.is_some())
    );
    let id = saved.id;
    let to = app.scene_library.canvas.unwrap().center();
    drag(&mut app, center(egui::Id::new(("launch-rect", id))), to);
    assert_eq!(app.selected_pane, 1);
    assert!(app.scene_inspected() && !app.sidebar_open);
    assert!(app.panes[1].audio_input == before.panes[1].audio_input);
    assert_eq!(app.panes[1].channel_name(), "Lead");
    assert_eq!(app.tiles, before.layout);
    let canvas = app.scene_library.canvas.unwrap();
    let from = center(egui::Id::new("scene-master-header"));
    let to = canvas.right_center() - Vec2::X * 6.;
    for events in [
        vec![egui::Event::PointerMoved(from), button(from, true)],
        vec![egui::Event::PointerMoved(from.lerp(to, 0.5))],
        vec![egui::Event::PointerMoved(to)],
        vec![button(to, false)],
    ] {
        workspace_frame(&mut app, &ctx, now, events);
    }
    app.scene_action(Action::Row(1));
    assert_eq!(app.studio.master_pane, Some(Edge::Right));
    assert_eq!(app.tiles, before.layout);
}

fn clip_app() -> SymphosApp {
    let mut app = app();
    app.panes.truncate(1);
    app.tiles = Some(Tile::Pane(0));
    app.panes[0] = ModulePane::new(ModuleKind::Spectrum);
    app.scene_macros.add_starters(&app.panes, 0);
    app.scene_library.view = crate::scenes::library::GridView::Text;
    app.manager.library_open = false;
    app.sidebar_open = false;
    app.scenes = crate::scenes::Book::new(app.capture_scene());
    app.toggle_session();
    app.ensure_launcher();
    app
}

fn session_click(app: &mut SymphosApp, ctx: &egui::Context, now: Instant, pos: Pos2) {
    workspace_frame(app, ctx, now, vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        workspace_frame(app, ctx, now, vec![button(pos, pressed)]);
    }
    workspace_frame(app, ctx, now, vec![]);
}

#[test]
fn session_input_and_mix_follow_the_visualizer_through_launch_and_reorder() {
    use crate::scenes::{Action, launcher::cell};
    use crate::signals::audio::Connection;
    let mut app = clip_app();
    app.scene_action(Action::Instrument(ModuleKind::Waterfall, cell(1, 0)));
    let bass = input_routing::add_route(
        &mut app.signal_ui.lock().unwrap().bank,
        "Bass",
        crate::signals::inserts::Effect::LowPass { hz: 180. },
    )
    .unwrap();
    let ctx = egui::Context::default();
    let now = Instant::now();
    settle_drawers(&mut app, &ctx, now);
    let rect = |id| ctx.data(|d| d.get_temp::<Rect>(id)).unwrap();
    let check = |column: usize, pane: usize| {
        let header = rect(egui::Id::new(("scene-track", column)));
        let input = rect(egui::Id::new(("session-input", pane)));
        let fader = rect(egui::Id::new(("mix-fader", Some(pane))));
        assert!((input.center().x - header.center().x).abs() < 1.);
        assert!(header.bottom() < input.top() && input.bottom() < fader.top());
        assert!((fader.left() - input.left()).abs() < 1.);
        (input, fader)
    };
    let (input, fader) = check(0, 0);
    check(1, 1);
    let master = rect(egui::Id::new(("mix-fader", None::<usize>)));
    assert!((master.top() - fader.top()).abs() <= 2.);
    session_click(&mut app, &ctx, now, input.center());
    let frame = workspace_frame(&mut app, &ctx, now, vec![]);
    let choice = frame
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.job.text == "Bass" => {
                Some(t.pos + t.galley.size() * 0.5)
            }
            _ => None,
        })
        .expect("shared source in track menu");
    session_click(&mut app, &ctx, now, choice);
    assert!(app.panes[0].audio_input == bass);
    session_click(&mut app, &ctx, now, fader.center());
    assert!(app.pending_scene.is_none());
    app.move_launcher_track(0, 2);
    app.scene_action(Action::Row(0));
    settle_drawers(&mut app, &ctx, now);
    check(0, 1);
    check(1, 0);
    assert_eq!(rect(egui::Id::new(("mix-fader", None::<usize>))), master);
    assert!(app.panes[0].audio_input == bass);
    assert!(app.panes[1].audio_input == Connection::Main);
    assert!((app.panes[0].layer.as_ref().unwrap().opacity - 0.5).abs() < 0.02);
    assert_eq!(app.panes[1].layer.as_ref().unwrap().opacity, 1.);
}

#[test]
fn session_faders_use_spare_height_and_keep_levels_when_resized_or_folded() {
    let mut app = clip_app();
    let ctx = egui::Context::default();
    let now = Instant::now();
    let fader = |channel| {
        ctx.data(|d| d.get_temp::<Rect>(egui::Id::new(("mix-fader", channel))))
            .unwrap()
    };
    let track = Some(0usize);
    let toggle_grid = |app: &mut SymphosApp| {
        let pos = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("session-section", "Scenes"))))
            .unwrap()
            .center();
        session_click(app, &ctx, now, pos);
    };
    for gaps in [true, false] {
        app.appearance.show_panel_gaps = gaps;
        app.dock_height = 320.;
        settle_drawers(&mut app, &ctx, now);
        assert_eq!(fader(track).height(), 22.);
        app.dock_height = 490.;
        settle_drawers(&mut app, &ctx, now);
        let short = fader(track);
        assert!(short.height() > 80.);
        assert!(!app.studio.session.mixer_previews_visible());
        app.dock_height = 550.;
        settle_drawers(&mut app, &ctx, now);
        let tall = fader(track);
        assert!(tall.height() > short.height());
        assert_eq!(tall.y_range(), fader(None).y_range());
        let point = tall.center() + Vec2::Y * ((tall.height() - 14.) * 0.25);
        session_click(&mut app, &ctx, now, point);
        assert!((app.panes[0].layer.unwrap().opacity - 0.25).abs() < 0.01);
        toggle_grid(&mut app);
        assert_eq!(tall, fader(track));
        toggle_grid(&mut app);
        app.dock_height = 300.;
        settle_drawers(&mut app, &ctx, now);
        assert_eq!(fader(track).height(), 22.);
        assert!((app.panes[0].layer.unwrap().opacity - 0.25).abs() < 0.01);
    }
}

#[test]
fn session_mute_and_solo_follow_tracks_without_changing_panes_or_pinned_output() {
    use crate::midi::remote::Control;
    use crate::scenes::{Action, launcher::cell};
    let mut app = clip_app();
    app.scene_action(Action::Instrument(ModuleKind::Sphere, cell(1, 0)));
    let ctx = egui::Context::default();
    let now = Instant::now();
    settle_drawers(&mut app, &ctx, now);
    let layout = app.canvas_layout();
    let click = |app: &mut SymphosApp, i: usize, control: Control| {
        let key = ("mix-switch", app.panes[i].instance_id(), control);
        let pos = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(key)))
            .unwrap()
            .center();
        session_click(app, &ctx, now, pos);
    };
    click(&mut app, 0, Control::Mute);
    assert!(!app.panes[0].layer.unwrap().visible);
    click(&mut app, 1, Control::Solo);
    assert_eq!(app.export_sources(&[0, 1]), (vec![1], None));
    assert_eq!(
        app.program_sources(&[0, 1], false, Some(0)),
        (vec![], Some(0))
    );
    app.scene_action(Action::LaunchEmpty(cell(1, 1)));
    assert_eq!(app.program_sources(&[0, 1], true, Some(0)), (vec![], None));
    app.scene_action(Action::Row(0));
    assert_eq!(app.export_sources(&[0, 1]), (vec![1], None));
    click(&mut app, 0, Control::Solo);
    assert_eq!(app.export_sources(&[0, 1]), (vec![0, 1], None));
    assert!(!app.panes[0].layer.unwrap().visible);
    click(&mut app, 1, Control::Solo);
    assert_eq!(app.export_sources(&[0, 1]), (vec![0], None));
    click(&mut app, 0, Control::Solo);
    assert_eq!(app.export_sources(&[0, 1]), (vec![0, 1], None));
    assert!(!app.panes[0].layer.unwrap().visible);
    click(&mut app, 0, Control::Mute);
    assert!(app.panes[0].layer.unwrap().visible);
    assert_eq!(app.canvas_layout(), layout);
}

#[test]
fn session_sections_hide_independently_and_keep_one_track_layout() {
    let mut app = clip_app();
    app.scene_action(crate::scenes::Action::Launch(1));
    app.dock_height = 270.;
    let ctx = egui::Context::default();
    let now = Instant::now();
    settle_drawers(&mut app, &ctx, now);
    assert!(app.scene_inspected() && app.scene_library.visible.contains(&1));
    app.scene_library.reveal_row = Some(7);
    settle_drawers(&mut app, &ctx, now);
    assert!(!app.scene_library.visible.contains(&1));
    let click = |app: &mut SymphosApp, key: &'static str, label: &'static str| {
        let pos = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new((key, label))))
            .unwrap()
            .center();
        session_click(app, &ctx, now, pos);
    };
    let fader = || {
        ctx.data(|d| d.get_temp::<Rect>(egui::Id::new(("mix-fader", Some(0usize)))))
            .unwrap()
    };
    let compact = fader();
    let header = || {
        ctx.data(|d| d.get_temp::<Rect>(egui::Id::new(("scene-track", 0usize))))
            .unwrap()
    };
    let master = || {
        ctx.data(|d| d.get_temp::<Rect>(egui::Id::new("scene-master-header")))
            .unwrap()
    };
    let original = (
        header(),
        master(),
        app.scene_library.canvas.unwrap(),
        app.dock_height,
    );
    let grid = app.scenes.launcher.clone();
    for label in ["Scenes", "Inputs", "Mixer"] {
        let toggle = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("session-section", label))))
            .unwrap();
        assert!(toggle.left() > master().right());
    }
    click(&mut app, "session-section", "Scenes");
    assert!(!app.studio.session.scenes && app.studio.session.mixer && app.studio.session.inputs);
    assert_eq!(compact, fader());
    assert_eq!(header().x_range(), original.0.x_range());
    assert_eq!(master().x_range(), original.1.x_range());
    assert!(app.scene_library.canvas.unwrap().height() > original.2.height());
    assert!(app.scene_library.visible.is_empty());
    assert!(app.scene_inspected());
    click(&mut app, "session-section", "Scenes");
    settle_drawers(&mut app, &ctx, now);
    assert!(app.scene_inspected() && !app.scene_library.visible.contains(&1));
    click(&mut app, "session-section", "Scenes");
    click(&mut app, "session-section", "Mixer");
    assert!(!app.studio.session.scenes && !app.studio.session.mixer && app.studio.session.inputs);
    click(&mut app, "session-section", "Inputs");
    assert!(!app.studio.session.scenes && !app.studio.session.mixer && !app.studio.session.inputs);
    click(&mut app, "test-dock-toggle", "Macros");
    assert!(app.scene_macros.open && !app.studio.session.open);
    click(&mut app, "test-dock-toggle", "Session");
    assert!(
        app.studio.session.open
            && !app.studio.session.scenes
            && !app.studio.session.mixer
            && !app.studio.session.inputs
    );
    click(&mut app, "session-section", "Mixer");
    assert!(app.studio.session.mixer_visible() && !app.studio.session.scenes);
    click(&mut app, "session-section", "Scenes");
    assert!(app.studio.session.scenes_visible() && !app.studio.session.inputs);
    click(&mut app, "session-section", "Inputs");
    assert_eq!(
        (
            header(),
            master(),
            app.scene_library.canvas.unwrap(),
            app.dock_height
        ),
        original
    );
    assert_eq!(compact, fader());
    assert!(app.scenes.launcher == grid && app.pending_scene.is_none());
}

#[test]
fn track_eye_hides_and_restores_the_canvas_without_restarting_the_clip() {
    use crate::scenes::{Action, launcher::cell};
    let mut app = clip_app();
    app.scene_action(Action::Instrument(ModuleKind::Waterfall, cell(1, 0)));
    app.scene_action(Action::Launch(1));
    let ctx = egui::Context::default();
    let now = Instant::now();
    let layout = app.tiles.clone();
    let click_eye = |app: &mut SymphosApp, show: bool| {
        settle_drawers(app, &ctx, now);
        let pos = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("scene-track-eye", 0usize))))
            .unwrap()
            .center();
        workspace_frame(
            app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(pos), button(pos, true)],
        );
        workspace_frame(app, &ctx, now, vec![button(pos, false)]);
        let action = app.pending_scene.take().unwrap();
        assert!(matches!(action, Action::SetTrackPaneVisible(0, state) if state == show));
        app.scene_action(action);
        let grid = app.scenes.launcher.as_ref().unwrap();
        assert_eq!(grid.tracks[0].pane_hidden, !show);
        assert!(grid.playing(1));
        assert_eq!(app.tiles, layout);
        assert_eq!(app.canvas_layout().unwrap().ids().contains(&0), show);
    };
    click_eye(&mut app, false);
    click_eye(&mut app, true);
    app.apply_pane_content(0, crate::app::pane_menu::PaneContent::Master);
    click_eye(&mut app, true);
    assert_eq!(
        app.pane_content(0),
        crate::app::pane_menu::PaneContent::Visualizer(0)
    );
}

#[test]
fn launcher_track_palette_colors_inherited_clips_and_keeps_drop_area_flat() {
    use crate::scenes::{Action, launcher::cell};
    let mut app = clip_app();
    // Show all eight drop targets with the mixer and input strips open.
    app.dock_height = 440.;
    app.scene_action(Action::CopyTo(1, cell(0, 1)));
    let custom = [42, 67, 189];
    app.scenes
        .launcher
        .as_mut()
        .unwrap()
        .clip_mut(2)
        .unwrap()
        .color = Some(custom);
    let ctx = egui::Context::default();
    let now = Instant::now();
    settle_drawers(&mut app, &ctx, now);
    let rect = |id| ctx.data(|d| d.get_temp::<Rect>(id)).unwrap();
    let header = rect(egui::Id::new(("scene-track", 0usize)));
    let pos = header.center();
    for pressed in [true, false] {
        workspace_frame(
            &mut app,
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
    for _ in 0..2 {
        workspace_frame(&mut app, &ctx, now, vec![]);
    }
    let rgb = [255, 148, 166];
    let swatch = rect(egui::Id::new(("channel-swatch", rgb))).center();
    workspace_frame(
        &mut app,
        &ctx,
        now,
        vec![egui::Event::PointerMoved(swatch), button(swatch, true)],
    );
    workspace_frame(&mut app, &ctx, now, vec![button(swatch, false)]);
    let color = app.pending_scene.take().unwrap();
    assert!(matches!(color, Action::TrackColor(0, Some(c)) if c == rgb));
    let automatic = app.mixer_color(Some(0));
    app.scene_action(color);

    let frame = workspace_frame(&mut app, &ctx, now, vec![]);
    let has_fill = |rect, [r, g, b]: [u8; 3]| {
        frame.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Rect(p)
                if p.rect == rect && p.fill == Color32::from_rgb(r, g, b))
        })
    };
    assert!(has_fill(header, rgb));
    assert!(has_fill(rect(egui::Id::new(("launch-rect", 1u64))), rgb));
    assert!(has_fill(rect(egui::Id::new(("launch-rect", 2u64))), custom));
    let drop_row = |r| rect(egui::Id::new(("add-track", r)));
    let first = drop_row(0usize);
    let last = drop_row(7usize);
    assert!(frame.shapes.iter().any(|shape| {
        matches!(&shape.shape, egui::Shape::Rect(p)
            if p.rect.left() == first.left()
                && p.rect.contains(first.center())
                && p.rect.contains(last.center()))
    }));
    assert!(!frame.shapes.iter().any(|shape| {
        matches!(&shape.shape, egui::Shape::Rect(p)
            if p.rect.left() == first.left() && p.rect.width() == first.width()
                && (first.top()..last.bottom()).contains(&p.rect.top())
                && p.rect.height() <= first.height())
    }));

    let launcher = app.scenes.launcher.as_ref().unwrap();
    let saved: crate::scenes::launcher::Launcher =
        serde_json::from_slice(&serde_json::to_vec(launcher).unwrap()).unwrap();
    assert_eq!(saved.tracks[0].color, Some(rgb));
    app.scene_action(Action::TrackColor(0, None));
    let track = &app.scenes.launcher.as_ref().unwrap().tracks[0];
    assert_eq!(app.clip_track_color(track, Some(0)), automatic);
    assert_eq!(app.mixer_color(Some(0)), automatic);
    app.undo_edit(false);
    assert_eq!(
        app.scenes.launcher.as_ref().unwrap().tracks[0].color,
        Some(rgb)
    );
}

#[test]
fn master_row_names_and_colors_survive_undo_and_save_without_editing_clips() {
    use crate::scenes::{Action, launcher::cell};
    let mut app = clip_app();
    let ctx = egui::Context::default();
    let grid = |app: &SymphosApp| app.scenes.launcher.clone().unwrap();
    app.begin_edit(true);
    let before = grid(&app);
    app.scene_action(Action::RenameRow(0, "  Intro  ".into()));
    app.scene_action(Action::RowColor(0, Some([90, 158, 237])));
    app.scene_action(Action::RenameRow(15, "Encore".into()));
    app.finish_edit();
    let edited = grid(&app);
    let cue = edited.master_row(0).unwrap();
    assert_eq!(cue.name, "Intro");
    assert_eq!(cue.color, Some([90, 158, 237]));
    assert!(before.clips == edited.clips && before.tracks == edited.tracks);
    assert_eq!(edited.display_rows(), 16);
    app.undo_edit(false);
    assert!(grid(&app).master_row(0).is_none());
    app.undo_edit(true);
    assert!(grid(&app) == edited);
    app.scene_action(Action::Move(1, cell(0, 2)));
    let path =
        std::env::temp_dir().join(format!("symphos-master-rows-{}.json", std::process::id()));
    app.save_project(&ctx, &path);
    app.finish_save(&ctx);
    crate::project::Project::open(&path).expect("decode project with named rows");
    app.scene_action(Action::RowColor(0, None));
    assert_eq!(grid(&app).master_row(0).unwrap().name, "Intro");
    app.scene_action(Action::RenameRow(0, String::new()));
    assert!(grid(&app).master_row(0).is_none());
    app.open_project(&path);
    let _ = std::fs::remove_file(path);
    let saved = grid(&app);
    assert!(saved.master_row(0) == Some(cue));
    assert_eq!(saved.master_row(15).unwrap().name, "Encore");
    assert!(saved.master_row(2).is_none());
    assert_eq!(saved.slot_of(1), Some(cell(0, 2)));
}

#[test]
fn master_row_context_palette_changes_only_the_target_row_without_launching() {
    use crate::scenes::{Action, launcher::cell};
    let mut app = clip_app();
    app.scene_action(Action::CopyTo(1, cell(0, 1)));
    let ctx = egui::Context::default();
    let now = Instant::now();
    settle_drawers(&mut app, &ctx, now);
    let pos = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("launch-row", 0usize))))
        .unwrap()
        .center();
    for pressed in [true, false] {
        workspace_frame(
            &mut app,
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
    let select = app.pending_scene.take().unwrap();
    assert!(matches!(select, Action::SelectRow));
    app.scene_action(select);
    for _ in 0..2 {
        workspace_frame(&mut app, &ctx, now, vec![]);
    }
    let rgb = [255, 148, 166];
    let swatch = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("channel-swatch", rgb))))
        .unwrap()
        .center();
    workspace_frame(
        &mut app,
        &ctx,
        now,
        vec![egui::Event::PointerMoved(swatch), button(swatch, true)],
    );
    workspace_frame(&mut app, &ctx, now, vec![button(swatch, false)]);
    let color = app.pending_scene.take().unwrap();
    assert!(matches!(color, Action::RowColor(0, Some(c)) if c == rgb));
    app.scene_action(color);
    let grid = app.scenes.launcher.as_ref().unwrap();
    assert_eq!(grid.master_row(0).unwrap().color, Some(rgb));
    assert!(grid.master_row(1).is_none());
    assert!(grid.playing(2));
}

#[test]
fn launcher_renames_clips_and_tracks_inline_without_launching() {
    use crate::scenes::{Action, ClipCommand, library::GridView};
    use egui::{Event, Key, Modifiers};
    let key = |key, modifiers| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    for view in [GridView::Text, GridView::Thumbnails, GridView::Live] {
        let ctx = egui::Context::default();
        let now = Instant::now();
        let mut app = clip_app();
        app.scene_library.view = view;
        settle_drawers(&mut app, &ctx, now);
        let click = |app: &mut SymphosApp, id| {
            let pos = ctx
                .data(|d| d.get_temp::<Rect>(egui::Id::new((id, 0usize))))
                .unwrap()
                .center();
            workspace_frame(
                app,
                &ctx,
                now,
                vec![Event::PointerMoved(pos), button(pos, true)],
            );
            workspace_frame(app, &ctx, now, vec![button(pos, false)]);
            let action = app.pending_scene.take().unwrap();
            app.scene_action(action);
        };
        click(&mut app, "scene-slot");
        workspace_frame(&mut app, &ctx, now, vec![key(Key::R, Modifiers::COMMAND)]);
        assert!(crate::shortcuts::editing_text(&ctx));
        assert!(!app.scene_browser.dialog_open());
        workspace_frame(&mut app, &ctx, now, vec![Event::Text("  Verse  ".into())]);
        workspace_frame(&mut app, &ctx, now, vec![key(Key::Enter, Modifiers::NONE)]);
        let action = app.pending_scene.take().unwrap();
        assert!(matches!(action, Action::RenameClip(1, _)));
        app.scene_action(action);
        assert_eq!(app.focused_clip(&ctx), Some(1));
        assert_eq!(
            app.scenes.launcher.as_ref().unwrap().clip(1).unwrap().name,
            "Verse"
        );
        app.scene_action(Action::Clip(1, ClipCommand::Rename));
        workspace_frame(&mut app, &ctx, now, vec![]);
        workspace_frame(&mut app, &ctx, now, vec![Event::Text("Discard".into())]);
        workspace_frame(&mut app, &ctx, now, vec![key(Key::Escape, Modifiers::NONE)]);
        assert!(app.pending_scene.is_none());
        assert!(!app.scene_library.editing_name());
        click(&mut app, "scene-track");
        workspace_frame(&mut app, &ctx, now, vec![key(Key::F2, Modifiers::NONE)]);
        assert!(crate::shortcuts::editing_text(&ctx));
        assert!(app.studio.rename_channel.is_none());
        workspace_frame(&mut app, &ctx, now, vec![Event::Text("Lead".into())]);
        let away = egui::pos2(500., 12.);
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![Event::PointerMoved(away), button(away, true)],
        );
        workspace_frame(&mut app, &ctx, now, vec![button(away, false)]);
        let action = app.pending_scene.take().unwrap();
        assert!(matches!(action, Action::RenameTrack(..)));
        app.scene_action(action);
        assert_eq!(app.panes[0].channel_name(), "Lead");
        let grid = app.scenes.launcher.as_ref().unwrap();
        assert!(grid.playing(1));
        assert_eq!(grid.clip(1).unwrap().name, "Verse");
    }
}

#[test]
fn master_row_rename_shortcut_targets_empty_row_and_keeps_tracks_blank() {
    use crate::scenes::Action;
    use egui::{Event, Key, Modifiers};
    let ctx = egui::Context::default();
    let now = Instant::now();
    let mut app = clip_app();
    settle_drawers(&mut app, &ctx, now);
    let pos = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("launch-row", 1usize))))
        .unwrap()
        .center();
    workspace_frame(
        &mut app,
        &ctx,
        now,
        vec![Event::PointerMoved(pos), button(pos, true)],
    );
    workspace_frame(&mut app, &ctx, now, vec![button(pos, false)]);
    let action = app.pending_scene.take().unwrap();
    assert!(matches!(action, Action::Row(1)));
    app.scene_action(action);
    assert!(app.track_blank(0));
    assert!(app.scene_inspected() && !app.sidebar_open);
    assert_eq!(app.focused_row(&ctx), Some(1));
    let key = |key, modifiers| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    workspace_frame(&mut app, &ctx, now, vec![key(Key::R, Modifiers::COMMAND)]);
    assert!(!app.scene_browser.dialog_open());
    assert!(crate::shortcuts::editing_text(&ctx));
    workspace_frame(&mut app, &ctx, now, vec![Event::Text("Bridge".into())]);
    workspace_frame(&mut app, &ctx, now, vec![key(Key::Enter, Modifiers::NONE)]);
    let action = app.pending_scene.take().unwrap();
    assert!(matches!(action, Action::RenameRow(1, _)));
    app.scene_action(action);
    let grid = app.scenes.launcher.as_ref().unwrap();
    assert_eq!(grid.master_row(1).unwrap().name, "Bridge");
    assert!(app.track_blank(0));
    assert_eq!(grid.clips.len(), 1);
}

#[test]
fn scene_clip_shortcuts_are_scoped_and_metadata_round_trips() {
    use crate::scenes::{Action, ClipCommand};
    use egui::{Event, Key, Modifiers};
    let ctx = egui::Context::default();
    let now = Instant::now();
    let mut app = clip_app();
    app.manager.library_open = false;
    use crate::scenes::launcher::cell;
    app.scene_action(Action::Clip(1, ClipCommand::Color(Some([55, 110, 140]))));
    app.scenes
        .launcher
        .as_mut()
        .unwrap()
        .clip_mut(1)
        .unwrap()
        .fade_seconds = Some(1.25);
    settle_drawers(&mut app, &ctx, now);
    let p = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("launch-rect", 1u64))))
        .unwrap()
        .center();
    workspace_frame(
        &mut app,
        &ctx,
        now,
        vec![Event::PointerMoved(p), button(p, true)],
    );
    workspace_frame(&mut app, &ctx, now, vec![button(p, false)]);
    let action = app.pending_scene.take().unwrap();
    app.scene_action(action);
    settle_drawers(&mut app, &ctx, now);
    assert_eq!(app.focused_clip(&ctx), Some(1));
    assert!(app.scene_inspected() && !app.sidebar_open);
    let key = |key: Key, modifiers: Modifiers| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    workspace_frame(&mut app, &ctx, now, vec![key(Key::D, Modifiers::COMMAND)]);
    assert_eq!(app.scenes.launcher.as_ref().unwrap().clips.len(), 2);
    assert_eq!(app.focused_clip(&ctx), Some(2));
    workspace_frame(&mut app, &ctx, now, vec![Event::Copy]);
    workspace_frame(&mut app, &ctx, now, vec![Event::Paste(String::new())]);
    assert_eq!(app.scenes.launcher.as_ref().unwrap().clips.len(), 3);
    workspace_frame(
        &mut app,
        &ctx,
        now,
        vec![key(Key::ArrowUp, Modifiers::NONE)],
    );
    assert_eq!(app.focused_clip(&ctx), Some(2));
    workspace_frame(&mut app, &ctx, now, vec![key(Key::Enter, Modifiers::NONE)]);
    assert!(app.scenes.launcher.as_ref().unwrap().playing(2));
    workspace_frame(&mut app, &ctx, now, vec![key(Key::Delete, Modifiers::NONE)]);
    assert!(!app.scene_browser.dialog_open());
    assert!(
        app.scenes
            .launcher
            .as_ref()
            .unwrap()
            .at_slot(cell(0, 1))
            .is_none()
    );
    assert_eq!(
        app.scenes.launcher.as_ref().unwrap().slot_of(3),
        Some(cell(0, 2))
    );
    assert_eq!(app.open_panes().len(), 1);
    let project = crate::project::Project::capture(app.workspace(&ctx));
    let saved = crate::project::Project::decode(&serde_json::to_vec(&project).unwrap()).unwrap();
    assert!(
        saved
            .scenes
            .launcher
            .unwrap()
            .clips
            .iter()
            .all(|s| s.color == Some([55, 110, 140]) && s.fade_seconds == Some(1.25))
    );
    app.scenes
        .launcher
        .as_mut()
        .unwrap()
        .clip_mut(1)
        .unwrap()
        .fade_seconds = Some(3.);
    assert!(!app.scenes.valid());
}

#[test]
fn scene_clip_empty_slot_blanks_track_and_selects_paste_destination() {
    use crate::scenes::{Action, ClipCommand};
    let mut app = clip_app();
    let ctx = egui::Context::default();
    let now = Instant::now();
    app.manager.library_open = false;
    use crate::scenes::launcher::cell;
    app.scene_action(Action::Clip(1, ClipCommand::Copy));
    settle_drawers(&mut app, &ctx, now);
    let layout = app.canvas_layout();
    for slot in [cell(0, 1), cell(0, 1), cell(0, 5)] {
        let pos = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("scene-slot", slot))))
            .unwrap()
            .center();
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(pos), button(pos, true)],
        );
        workspace_frame(&mut app, &ctx, now, vec![button(pos, false)]);
        let action = app.pending_scene.take().unwrap();
        app.scene_action(action);
        assert!(app.track_blank(0));
        assert!(!app.panes[0].is_frozen());
        assert_eq!(app.focused_slot(&ctx), Some(slot));
        assert_eq!(app.scenes.launcher.as_ref().unwrap().clips.len(), 1);
        assert_eq!(app.canvas_layout(), layout);
        assert!(!app.scene_inspected());
    }
    workspace_frame(&mut app, &ctx, now, vec![egui::Event::Paste(String::new())]);
    assert!(
        app.scenes
            .launcher
            .as_ref()
            .unwrap()
            .at_slot(cell(0, 1))
            .is_none()
    );
    assert!(
        app.scenes
            .launcher
            .as_ref()
            .unwrap()
            .at_slot(cell(0, 5))
            .is_some()
    );
    assert_eq!(app.scenes.active_scene, 1);
    assert_eq!(app.canvas_layout(), layout);
}

#[test]
fn scene_clip_multiselect_skips_holes_and_deletes_in_one_undo() {
    use crate::scenes::{Action, ClipCommand};
    use egui::{Event, Key, Modifiers};
    let mut app = clip_app();
    let ctx = egui::Context::default();
    let now = Instant::now();
    app.manager.library_open = false;
    app.sidebar_open = false;
    use crate::scenes::launcher::cell;
    for slot in [1, 3, 4, 5] {
        app.scene_action(Action::Instrument(ModuleKind::Spectrum, cell(0, slot)));
    }
    settle_drawers(&mut app, &ctx, now);
    let click = |app: &mut SymphosApp, index: usize, modifiers: Modifiers| {
        let pos = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("scene-slot", cell(0, index)))))
            .unwrap()
            .center();
        for pressed in [true, false] {
            workspace_frame(
                app,
                &ctx,
                now,
                vec![
                    Event::ModifiersChanged(modifiers),
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        pressed,
                        button: egui::PointerButton::Primary,
                        modifiers,
                    },
                ],
            );
        }
        assert!(app.pending_scene.is_none());
    };
    let key = |app: &mut SymphosApp, key: Key, modifiers: Modifiers| {
        workspace_frame(
            app,
            &ctx,
            now,
            vec![
                Event::ModifiersChanged(modifiers),
                Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                },
            ],
        );
    };
    click(&mut app, 5, Modifiers::COMMAND);
    click(&mut app, 1, Modifiers::COMMAND);
    click(&mut app, 4, Modifiers::SHIFT);
    assert_eq!(app.scene_library.clips.ids, vec![2, 3, 4]);
    click(&mut app, 3, Modifiers::COMMAND);
    assert_eq!(app.scene_library.clips.ids, vec![2, 4]);
    app.scene_action(Action::Clip(2, ClipCommand::Color(Some([23, 45, 67]))));
    assert_eq!(
        app.scenes
            .launcher
            .as_ref()
            .unwrap()
            .at_slot(cell(0, 4))
            .unwrap()
            .color,
        Some([23, 45, 67])
    );
    assert_eq!(
        app.scenes
            .launcher
            .as_ref()
            .unwrap()
            .at_slot(cell(0, 3))
            .unwrap()
            .color,
        None
    );
    assert_eq!(app.scenes.active_scene, 1);
    key(&mut app, Key::Backspace, Modifiers::NONE);
    assert!(!app.scene_browser.dialog_open());
    assert_eq!(app.scenes.launcher.as_ref().unwrap().clips.len(), 3);
    assert!(
        app.scenes
            .launcher
            .as_ref()
            .unwrap()
            .at_slot(cell(0, 1))
            .is_none()
            && app
                .scenes
                .launcher
                .as_ref()
                .unwrap()
                .at_slot(cell(0, 4))
                .is_none()
    );
    assert_eq!(
        app.scenes.launcher.as_ref().unwrap().slot_of(3),
        Some(cell(0, 3))
    );
    app.undo_edit(false);
    assert_eq!(
        app.scenes.launcher.as_ref().unwrap().slot_of(2),
        Some(cell(0, 1))
    );
    assert_eq!(
        app.scenes.launcher.as_ref().unwrap().slot_of(4),
        Some(cell(0, 4))
    );
    key(&mut app, Key::ArrowDown, Modifiers::SHIFT);
    key(&mut app, Key::A, Modifiers::COMMAND);
    assert_eq!(app.scene_library.clips.ids.len(), 5);
    key(&mut app, Key::Delete, Modifiers::NONE);
    assert_eq!(app.scenes.launcher.as_ref().unwrap().clips.len(), 0);
    assert_eq!(app.scenes.active_scene, 1);
    app.undo_edit(false);
    assert_eq!(app.scenes.launcher.as_ref().unwrap().clips.len(), 5);
    assert!(app.scenes.valid());
}

#[test]
fn master_duplicate_shortcut_inserts_independent_sparse_rows_and_keeps_focus() {
    use crate::scenes::{Action, launcher::cell};
    use egui::{Event, Key, Modifiers};
    let ctx = egui::Context::default();
    let now = Instant::now();
    let mut app = clip_app();
    app.scene_action(Action::Instrument(ModuleKind::Sphere, cell(1, 0)));
    app.scene_action(Action::Instrument(ModuleKind::Floraison, cell(2, 1)));
    app.scene_action(Action::CopyTo(1, cell(0, 1)));
    app.scene_action(Action::RenameRow(0, "Intro".into()));
    app.scene_action(Action::RowColor(0, Some([41, 42, 43])));
    app.scene_action(Action::RenameRow(1, "Chorus".into()));
    let clip = app.scenes.launcher.as_mut().unwrap().clip_mut(1).unwrap();
    clip.name = "Blue".into();
    clip.note = "Break".into();
    clip.color = Some([12, 40, 129]);
    clip.fade_seconds = Some(0.4);
    settle_drawers(&mut app, &ctx, now);
    let pos = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("launch-row", 0usize))))
        .unwrap()
        .center();
    workspace_frame(
        &mut app,
        &ctx,
        now,
        vec![Event::PointerMoved(pos), button(pos, true)],
    );
    workspace_frame(&mut app, &ctx, now, vec![button(pos, false)]);
    let launch = app.pending_scene.take().unwrap();
    app.scene_action(launch);
    let press = |app: &mut SymphosApp, key, modifiers| {
        workspace_frame(
            app,
            &ctx,
            now,
            vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
        );
        workspace_frame(
            app,
            &ctx,
            now,
            vec![Event::Key {
                key,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers,
            }],
        );
    };
    app.sync_playing_clips();
    let before = app.scenes.launcher.clone().unwrap();
    let mut settings = app.panes[1].copy_settings();
    assert!(crate::macros::set(&mut settings, "yaw", 0.75));
    assert!(app.panes[1].paste_settings(&settings));
    press(&mut app, Key::D, Modifiers::COMMAND);
    assert_eq!(app.focused_row(&ctx), Some(1));
    let grid = app.scenes.launcher.as_ref().unwrap();
    assert_eq!(grid.display_rows(), 9);
    assert!(grid.master_row(1) == before.master_row(0));
    assert!(grid.master_row(2) == before.master_row(1));
    assert!(grid.at_slot(cell(2, 1)).is_none());
    for c in 0..3 {
        assert!(grid.at_slot(cell(c, 2)) == before.at_slot(cell(c, 1)));
    }
    for c in 0..2 {
        let mut copy = grid.at_slot(cell(c, 1)).unwrap().clone();
        let original = grid.at_slot(cell(c, 0)).unwrap();
        assert_ne!(copy.id, original.id);
        copy.id = original.id;
        assert!(copy == *original);
    }
    for c in 0..2 {
        assert!(grid.playing(grid.at_slot(cell(c, 1)).unwrap().id));
    }
    assert!(app.track_blank(2));
    assert!(
        grid.at_slot(1).unwrap().state.panes[0]
            .settings
            .contains(&settings)
    );
    assert!(app.scenes.valid());
    let mut changed = settings.clone();
    assert!(crate::macros::set(&mut changed, "yaw", -0.25));
    assert!(app.panes[1].paste_settings(&changed));
    let target = app.panes[1].target_context();
    let original_depth = app.scene_macros.slots_for(&target)[0].depth;
    let depth = if original_depth < 0.5 { 0.9 } else { 0.1 };
    app.scene_macros.slots_for_mut(&target)[0].depth = depth;
    app.sync_playing_clips();
    let first = app.scenes.launcher.clone().unwrap();
    press(&mut app, Key::D, Modifiers::COMMAND);
    assert_eq!(app.focused_row(&ctx), Some(2));
    assert_eq!(app.scenes.launcher.as_ref().unwrap().display_rows(), 10);
    app.undo_edit(false);
    assert!(app.scenes.launcher.as_ref() == Some(&first));
    workspace_frame(&mut app, &ctx, now, vec![]);
    assert_eq!(app.focused_row(&ctx), Some(1));
    app.undo_edit(true);
    workspace_frame(&mut app, &ctx, now, vec![]);
    assert_eq!(app.focused_row(&ctx), Some(2));
    press(&mut app, Key::ArrowUp, Modifiers::NONE);
    assert_eq!(app.focused_row(&ctx), Some(1));
    press(&mut app, Key::Enter, Modifiers::NONE);
    assert!(app.pending_scene.is_none());
    assert!(app.panes[1].copy_settings() == changed);
    assert_eq!(app.scene_macros.slots_for(&target)[0].depth, depth);
    app.scene_action(Action::Row(0));
    assert!(app.panes[1].copy_settings() == settings);
    assert_eq!(app.scene_macros.slots_for(&target)[0].depth, original_depth);
    app.scene_action(Action::Row(1));
    let grid = app.scenes.launcher.as_ref().unwrap();
    assert!(grid.playing(grid.at_slot(cell(1, 1)).unwrap().id));
    assert!(app.track_blank(2));
    press(&mut app, Key::I, Modifiers::COMMAND);
    assert_eq!(app.focused_row(&ctx), Some(2));
    assert!(
        app.scenes
            .launcher
            .as_ref()
            .unwrap()
            .at_slot(cell(0, 2))
            .is_none()
    );
    app.menu_action(&ctx, crate::project_menu::Action::DuplicateScene);
    assert_eq!(app.scenes.launcher.as_ref().unwrap().display_rows(), 12);
    assert!((0..3).all(|i| app.track_blank(i)));
    assert_eq!(app.scenes.scenes.len(), 1);
    assert!(app.scenes.valid());
}

#[test]
fn master_row_insertion_handles_mixed_playback_reordered_tracks_and_capacity() {
    use crate::scenes::{
        Action, RowCommand as Row,
        launcher::{ROWS, cell},
    };
    let mut app = clip_app();
    app.scene_action(Action::Instrument(ModuleKind::Sphere, cell(1, 1)));
    app.scene_action(Action::EditRow(1, Row::Capture));
    let grid = app.scenes.launcher.as_ref().unwrap();
    for c in 0..2 {
        let copy = grid.at_slot(cell(c, 2)).unwrap();
        assert!(grid.playing(copy.id));
        assert_ne!(copy.id, grid.at_slot(cell(c, c)).unwrap().id);
    }
    app.scene_action(Action::EditRow(2, Row::Copy));
    app.scene_action(Action::MoveTrack(1, 0));
    app.scene_action(Action::EditRow(2, Row::Paste));
    app.scene_action(Action::EditRow(3, Row::MoveUp));
    let grid = app.scenes.launcher.as_ref().unwrap();
    for (c, kind) in [ModuleKind::Sphere, ModuleKind::Spectrum]
        .into_iter()
        .enumerate()
    {
        assert_eq!(grid.at_slot(cell(c, 2)).unwrap().state.panes[0].kind, kind);
        assert!(grid.playing(grid.at_slot(cell(c, 3)).unwrap().id));
    }
    app.scene_action(Action::EditRow(2, Row::Cut));
    assert!(app.scenes.valid());
    app.scene_action(Action::RenameRow(ROWS - 1, "End".into()));
    let full = app.scenes.launcher.clone();
    app.scene_action(Action::EditRow(0, Row::Duplicate));
    assert!(app.scenes.launcher == full);
    assert!(app.storage.notice.is_some());
}

#[test]
fn master_delete_removes_only_one_row_across_tracks_and_undo_restores_it() {
    use crate::scenes::{Action, launcher::cell};
    use egui::{Event, Key, Modifiers};
    let ctx = egui::Context::default();
    let now = Instant::now();
    let mut app = clip_app();
    app.scene_action(Action::Instrument(ModuleKind::Sphere, cell(1, 0)));
    app.scene_action(Action::CopyTo(1, cell(0, 2)));
    app.scene_action(Action::RenameRow(0, "Intro".into()));
    app.scene_action(Action::RowColor(0, Some([10, 20, 30])));
    app.scene_action(Action::RenameRow(2, "Bridge".into()));
    app.scene_action(Action::RowColor(2, Some([20, 30, 40])));
    settle_drawers(&mut app, &ctx, now);
    let pos = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("launch-row", 0usize))))
        .unwrap()
        .center();
    for key in [Key::Backspace, Key::Delete] {
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![Event::PointerMoved(pos), button(pos, true)],
        );
        workspace_frame(&mut app, &ctx, now, vec![button(pos, false)]);
        let action = app.pending_scene.take().unwrap();
        assert!(matches!(action, Action::Row(0)));
        app.scene_action(action);
        app.sync_playing_clips();
        let original = app.scenes.launcher.clone().unwrap();
        let layout = app.tiles.clone();
        assert!(
            app.menu_item_state(&ctx, crate::project_menu::Action::DeleteScene)
                .enabled
        );
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        let grid = app.scenes.launcher.as_ref().unwrap();
        assert!(grid.master_row(0).is_none());
        assert_eq!(grid.display_rows(), 7);
        assert_eq!(grid.clips.len(), 1);
        assert_eq!(grid.tracks.len(), 2);
        assert!(grid.tracks.iter().all(|t| t.playing.is_none()));
        assert!(grid.master_row(1) == original.master_row(2));
        assert!(grid.at_slot(cell(0, 1)) == original.at_slot(cell(0, 2)));
        assert_eq!(app.tiles, layout);
        assert!(app.scenes.valid());
        app.undo_edit(false);
        assert!(app.scenes.launcher.as_ref() == Some(&original));
    }
    app.scene_action(Action::AddRow);
    assert_eq!(app.scenes.launcher.as_ref().unwrap().display_rows(), 9);
    app.scene_action(Action::DeleteRow(1));
    let grid = app.scenes.launcher.as_ref().unwrap();
    assert_eq!(grid.display_rows(), 8);
    assert_eq!(grid.master_row(1).unwrap().name, "Bridge");
    assert!(grid.playing(1));
    app.undo_edit(false);
    assert_eq!(app.scenes.launcher.as_ref().unwrap().display_rows(), 9);
    app.undo_edit(true);
    assert_eq!(app.scenes.launcher.as_ref().unwrap().display_rows(), 8);
}

#[test]
fn master_click_replaces_a_manual_mix_including_empty_tracks_and_rows() {
    use crate::scenes::{Action, launcher::cell};
    let mut app = clip_app();
    app.scene_action(Action::Instrument(ModuleKind::Sphere, cell(1, 0)));
    app.scene_action(Action::CopyTo(1, cell(0, 1)));
    let ctx = egui::Context::default();
    let now = Instant::now();
    settle_drawers(&mut app, &ctx, now);
    let click = |app: &mut SymphosApp, key: (&str, usize)| {
        let pos = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(key)))
            .unwrap()
            .center();
        workspace_frame(
            app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(pos), button(pos, true)],
        );
        workspace_frame(app, &ctx, now, vec![button(pos, false)]);
        let action = app.pending_scene.take().unwrap();
        app.scene_action(action);
        workspace_frame(app, &ctx, now, vec![]);
    };
    let check = |app: &SymphosApp, rows: [Option<usize>; 2]| {
        let grid = app.scenes.launcher.as_ref().unwrap();
        for (c, row) in rows.into_iter().enumerate() {
            assert_eq!(
                grid.tracks[c].playing,
                row.map(|r| grid.at_slot(cell(c, r)).unwrap().id)
            );
            assert_eq!(app.track_blank(c), row.is_none());
        }
    };
    click(&mut app, ("launch-row", 0));
    check(&app, [Some(0), Some(0)]);
    click(&mut app, ("scene-slot", cell(0, 1)));
    check(&app, [Some(1), Some(0)]);
    click(&mut app, ("launch-row", 1));
    check(&app, [Some(1), None]);
    click(&mut app, ("scene-slot", cell(1, 0)));
    check(&app, [Some(1), Some(0)]);
    click(&mut app, ("launch-row", 2));
    check(&app, [None, None]);
    assert_eq!(app.program_sources(&[0, 1], true, Some(0)), (vec![], None));
    click(&mut app, ("launch-row", 0));
    check(&app, [Some(0), Some(0)]);
}

#[test]
fn scene_clip_tracks_are_independent_and_row_launch_blanks_empty_slots() {
    use crate::scenes::{Action, launcher::cell};
    let mut app = clip_app();
    let ctx = egui::Context::default();
    let kind = ModuleKind::Spectrum;
    let first = app.panes[0].instance_id().to_owned();
    app.scene_action(Action::Instrument(kind, cell(1, 0)));
    assert_eq!(app.open_panes().len(), 2);
    assert_eq!(app.panes[0].instance_id(), first);
    assert_ne!(app.panes[1].instance_id(), first);
    assert_eq!(app.track_pane(0), Some(0));
    assert_eq!(app.track_pane(1), Some(1));
    let target = app.panes[0].target_context();
    let other = app.panes[1].target_context();
    let binding = crate::midi::Binding {
        number: Some(29),
        ..Default::default()
    };
    app.scene_macros.slots_for_mut(&target)[0].controller = Some(binding.clone());
    assert!(app.scene_macros.slots_for(&other)[0].controller.is_none());
    app.panes[0].layer.as_mut().unwrap().opacity = 0.31;
    app.panes[0].audio_input = input_routing::add_route(
        &mut app.signal_ui.lock().unwrap().bank,
        "Kick",
        crate::signals::inserts::Effect::LowPass { hz: 120. },
    )
    .unwrap();
    let layout = app.tiles.clone();
    let before = app.capture_scene();
    let p = app.storage.instrument_presets(kind, None)[1].clone();
    let PresetContent::Component(settings) = p.content else {
        unreachable!()
    };
    app.scene_action(Action::InstrumentPreset(p.id.clone(), cell(0, 1)));
    app.scene_action(Action::InstrumentPreset(p.id.clone(), cell(1, 1)));
    assert!(app.panes[0].copy_settings() != *settings);
    let id = app
        .scenes
        .launcher
        .as_ref()
        .unwrap()
        .at_slot(cell(0, 1))
        .unwrap()
        .id;
    app.scene_action(Action::Launch(id));
    assert!(app.panes[0].copy_settings() == *settings);
    assert!(app.panes[1].snapshot() == before.panes[1]);
    assert!(app.scene_inspected() && !app.sidebar_open);
    app.scene_action(Action::Row(1));
    assert!(app.panes[1].copy_settings() == *settings);
    app.scene_action(Action::Instrument(kind, cell(0, 3)));
    app.scene_action(Action::Row(3));
    assert!(app.panes[0].copy_settings() != *settings);
    assert!(!app.track_blank(0) && app.track_blank(1));
    assert_eq!(app.program_sources(&[0, 1], true, Some(1)), (vec![0], None));
    assert!(app.panes[1].copy_settings() == *settings);
    assert_eq!(app.tiles, layout);
    assert!(app.panes[0].audio_input == before.panes[0].audio_input);
    assert!(app.panes[0].layer == before.panes[0].layer);
    assert!(app.scene_macros.slots_for(&target)[0].controller == Some(binding));
    app.scene_macros.slots_for_mut(&target)[0].depth = 0.63;
    app.scene_action(Action::Capture(Some(0), cell(0, 4)));
    app.scene_macros.slots_for_mut(&target)[0].depth = 0.12;
    app.scene_action(Action::Row(4));
    assert_eq!(app.scene_macros.slots_for(&target)[0].depth, 0.12);
    app.scene_action(Action::Row(3));
    assert_eq!(app.scene_macros.slots_for(&target)[0].depth, 0.63);
    app.scene_action(Action::Row(4));
    assert_eq!(app.scene_macros.slots_for(&target)[0].depth, 0.12);
    let saved = app.scenes.launcher.clone();
    app.begin_edit(true);
    app.scene_action(Action::Instrument(ModuleKind::Sphere, cell(0, 1)));
    app.finish_edit();
    assert_eq!(app.panes[0].kind, ModuleKind::Sphere);
    assert!(app.scenes.launcher.as_ref().unwrap().at_slot(0).is_none());
    assert_eq!(app.panes[0].instance_id(), first);
    assert_eq!(app.panes[1].kind, kind);
    app.undo_edit(false);
    assert!(app.scenes.launcher == saved);
    assert_eq!(app.panes[0].kind, kind);
    app.undo_edit(true);
    assert_eq!(app.panes[0].kind, ModuleKind::Sphere);
    app.undo_edit(false);
    assert!(app.scenes.valid());
    app.scene_action(Action::Row(1));
    assert!(!app.track_blank(0) && !app.track_blank(1));
    app.scene_action(Action::LaunchEmpty(cell(0, 2)));
    assert!(app.track_blank(0) && !app.track_blank(1));
    assert_eq!(app.program_sources(&[0, 1], true, Some(0)), (vec![1], None));
    assert_eq!(app.program_sources(&[0, 1], false, Some(0)), (vec![], None));
    assert_eq!(
        app.program_sources(&[0, 1], false, Some(1)),
        (vec![], Some(1))
    );
    assert_eq!(app.program_sources(&[0], true, Some(0)), (vec![], None));
    assert!(app.panes[0].layer == before.panes[0].layer);
    let path = std::env::temp_dir().join(format!("symphos-launcher-{}.json", std::process::id()));
    app.save_project(&ctx, &path);
    app.finish_save(&ctx);
    app.remove_instrument(0);
    assert_eq!(app.track_pane(0), Some(1));
    app.open_project(&path);
    let _ = std::fs::remove_file(path);
    assert_eq!(app.track_pane(0), Some(0));
    assert_eq!(app.track_pane(1), Some(1));
    assert_eq!(app.tiles, layout);
    assert!(app.track_blank(0) && !app.track_blank(1));
    app.scene_action(Action::Launch(id));
    assert!(!app.track_blank(0));
    assert!(app.panes[0].copy_settings() == *settings);
    assert!(app.panes[1].copy_settings() == *settings);
}

#[test]
fn scene_track_drag_guides_and_mixer_reorder_preserve_sparse_banks() {
    use crate::scenes::{Action, launcher::cell};
    use egui::Event;
    let mut app = clip_app();
    app.scene_action(Action::Instrument(ModuleKind::Waterfall, cell(1, 0)));
    app.scene_action(Action::Instrument(ModuleKind::Spectrum, cell(2, 0)));
    app.scene_action(Action::CopyTo(1, cell(0, 5)));
    app.scene_action(Action::RenameRow(5, "Coda".into()));
    let ctx = egui::Context::default();
    let now = Instant::now();
    settle_drawers(&mut app, &ctx, now);
    let layout = app.tiles.clone();
    let original = app.scenes.launcher.clone().unwrap();
    let header = |i: usize| {
        ctx.data(|d| d.get_temp::<Rect>(egui::Id::new(("scene-track", i))))
            .unwrap()
    };
    let drag = |app: &mut SymphosApp, src: Pos2, dest: Pos2, guide: Option<f32>| {
        workspace_frame(
            app,
            &ctx,
            now,
            vec![Event::PointerMoved(src), button(src, true)],
        );
        workspace_frame(
            app,
            &ctx,
            now,
            vec![Event::PointerMoved(src.lerp(dest, 0.5))],
        );
        let out = workspace_frame(app, &ctx, now, vec![Event::PointerMoved(dest)]);
        if let Some(x) = guide {
            let visible = out.shapes.iter().any(|s| {
                matches!(&s.shape,
                    egui::Shape::LineSegment { points, stroke }
                    if (stroke.width - 1.5).abs() < 0.01 && (points[0].x - x).abs() < 0.1
                        && points[0].x == points[1].x && points[1].y - points[0].y > if app.studio.session.scenes { 90. } else { 28. }
                )
            });
            assert!(visible, "missing column guide at {x}");
        }
        workspace_frame(app, &ctx, now, vec![button(dest, false)]);
        if guide.is_some() {
            let action = app.pending_scene.take().expect("missing column move");
            assert!(matches!(action, Action::MoveTrack(..)));
            app.scene_action(action);
        }
        settle_drawers(app, &ctx, now);
    };
    let order = |app: &SymphosApp| layers::stack(&app.panes, &app.open_panes());
    drag(
        &mut app,
        header(0).center(),
        header(2).right_center() + Vec2::new(-8., 48.),
        Some(header(2).right() + 1.),
    );
    assert_eq!(order(&app), vec![1, 2, 0]);
    let grid = app.scenes.launcher.as_ref().unwrap();
    assert!(grid.tracks[2] == original.tracks[0]);
    assert!(grid.at_slot(cell(2, 5)) == original.at_slot(cell(0, 5)));
    assert!(grid.at_slot(cell(0, 5)).is_none());
    assert!(grid.master_row(5) == original.master_row(5));
    assert_eq!(grid.clips.len(), original.clips.len());
    assert!(app.scenes.valid());
    assert_eq!(app.tiles, layout);
    app.undo_edit(false);
    assert!(app.scenes.launcher.as_ref() == Some(&original));
    app.undo_edit(true);
    assert_eq!(order(&app), vec![1, 2, 0]);
    settle_drawers(&mut app, &ctx, now);
    drag(
        &mut app,
        header(2).center(),
        header(0).left_center() + Vec2::X * 5.,
        Some(header(0).left() + 1.),
    );
    assert_eq!(order(&app), vec![0, 1, 2]);
    assert!(app.scenes.launcher.as_ref() == Some(&original));
    app.open_mixer();
    settle_drawers(&mut app, &ctx, now);
    drag(
        &mut app,
        header(1).center(),
        header(0).left_center() + Vec2::X * 5.,
        Some(header(0).left() + 1.),
    );
    assert_eq!(order(&app), vec![1, 0, 2]);
    assert_eq!(app.track_pane(1), Some(0));
    assert!(
        app.scenes.launcher.as_ref().unwrap().at_slot(cell(1, 5)) == original.at_slot(cell(0, 5))
    );
}

#[test]
fn scene_clip_scroll_zoom_and_orbit_are_local_even_during_inertia() {
    use crate::scenes::{Action, ClipCommand, launcher::cell};
    use egui::Event;
    for kind in [
        ModuleKind::Sphere,
        ModuleKind::Waterfall,
        ModuleKind::Strata,
        ModuleKind::Caldera,
        ModuleKind::Floraison,
    ] {
        let mut app = clip_app();
        app.scene_action(Action::Instrument(kind, 0));
        let source = app.scenes.launcher.as_ref().unwrap().at_slot(0).unwrap().id;
        app.scene_action(Action::Clip(source, ClipCommand::Duplicate));
        let copy = app
            .scenes
            .launcher
            .as_ref()
            .unwrap()
            .at_slot(cell(0, 1))
            .unwrap()
            .id;
        let ctx = egui::Context::default();
        let now = Instant::now();
        settle_drawers(&mut app, &ctx, now);
        let pos = egui::pos2(300., 160.);
        let pose = |app: &SymphosApp| {
            let settings = app.panes[0].copy_settings();
            ["zoom", "yaw", "elevation"].map(|k| crate::macros::get(&settings, k).unwrap())
        };
        let change = |app: &mut SymphosApp, scroll: f32| {
            workspace_frame(
                app,
                &ctx,
                now,
                vec![Event::PointerMoved(pos), button(pos, true)],
            );
            let end = pos + Vec2::new(scroll * 0.35, scroll * 0.25);
            workspace_frame(app, &ctx, now, vec![Event::PointerMoved(end)]);
            workspace_frame(
                app,
                &ctx,
                now,
                vec![
                    button(end, false),
                    Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: Vec2::new(0., scroll),
                        phase: egui::TouchPhase::Move,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            pose(app)
        };
        let initial = pose(&app);
        let second = change(&mut app, 160.);
        assert_ne!(initial[0], second[0], "{kind:?}");
        assert_ne!(initial[1..], second[1..], "{kind:?}");
        app.scene_action(Action::Launch(source));
        workspace_frame(&mut app, &ctx, now, vec![]);
        assert_eq!(
            pose(&app),
            initial,
            "{kind:?} inherited camera after switching"
        );
        let first = change(&mut app, -120.);
        assert_ne!(first[0], second[0]);
        assert_ne!(first[1..], second[1..]);
        app.scene_action(Action::Row(1));
        workspace_frame(&mut app, &ctx, now, vec![]);
        assert_eq!(pose(&app), second, "{kind:?} lost copy");
        app.scene_action(Action::Launch(source));
        workspace_frame(&mut app, &ctx, now, vec![]);
        assert_eq!(pose(&app), first, "{kind:?} lost source");
        assert!(!app.scenes.launcher.as_ref().unwrap().playing(copy));
    }
}

#[test]
fn scene_clip_duplicate_keeps_independent_camera_across_launches_and_save() {
    use crate::scenes::{Action, ClipCommand, launcher::cell};
    let mut app = clip_app();
    app.scene_action(Action::Instrument(ModuleKind::Sphere, 0));
    let set_yaw = |app: &mut SymphosApp, yaw| {
        let mut settings = app.panes[0].copy_settings();
        assert!(crate::macros::set(&mut settings, "yaw", yaw));
        assert!(app.panes[0].paste_settings(&settings));
    };
    let check_yaw = |app: &SymphosApp, yaw: f64| {
        let value = crate::macros::get(&app.panes[0].copy_settings(), "yaw").unwrap();
        assert!((value - yaw).abs() < 1e-5, "expected {yaw}, got {value}");
    };
    let source = app.scenes.launcher.as_ref().unwrap().at_slot(0).unwrap().id;
    set_yaw(&mut app, -0.7);
    app.scene_action(Action::Clip(source, ClipCommand::Duplicate));
    let grid = app.scenes.launcher.as_ref().unwrap();
    let copy = grid.at_slot(cell(0, 1)).unwrap().id;
    assert!(grid.playing(copy));
    check_yaw(&app, -0.7);
    app.begin_edit(true);
    set_yaw(&mut app, 1.1);
    app.finish_edit();
    let saved = &app
        .scenes
        .launcher
        .as_ref()
        .unwrap()
        .clip(copy)
        .unwrap()
        .state
        .panes[0];
    let sphere = saved
        .settings
        .iter()
        .find(|s| s.kind() == ModuleKind::Sphere)
        .unwrap();
    assert!((crate::macros::get(sphere, "yaw").unwrap() - 1.1).abs() < 1e-5);
    app.scene_action(Action::Launch(source));
    check_yaw(&app, -0.7);
    set_yaw(&mut app, 0.4);
    app.scene_action(Action::Row(1));
    check_yaw(&app, 1.1);
    set_yaw(&mut app, 1.6);
    let path =
        std::env::temp_dir().join(format!("symphos-clip-camera-{}.json", std::process::id()));
    app.save_project(&egui::Context::default(), &path);
    app.finish_save(&egui::Context::default());
    assert!(path.exists());
    app.open_project(&path);
    let _ = std::fs::remove_file(path);
    app.scene_action(Action::Launch(source));
    check_yaw(&app, 0.4);
    app.scene_action(Action::Launch(copy));
    check_yaw(&app, 1.6);
}

#[test]
fn scene_clip_shortcuts_toggle_browser_and_selected_clip_properties() {
    use egui::{Event, Key, Modifiers};
    let mut app = clip_app();
    let ctx = egui::Context::default();
    let now = Instant::now();
    app.scene_action(crate::scenes::Action::Launch(1));
    settle_drawers(&mut app, &ctx, now);
    let command = |app: &mut SymphosApp, key| {
        for pressed in [true, false] {
            workspace_frame(
                app,
                &ctx,
                now,
                vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::COMMAND,
                }],
            );
        }
    };
    assert!(app.scene_inspected() && !app.sidebar_open);
    command(&mut app, Key::P);
    assert!(app.sidebar_open && app.scene_inspected());
    command(&mut app, Key::B);
    assert!(app.manager.library_open && app.sidebar_open && app.studio.session.scenes_visible());
    command(&mut app, Key::B);
    assert!(!app.manager.library_open);
    command(&mut app, Key::P);
    assert!(!app.sidebar_open);
}

#[test]
fn scene_clip_transport_option_drag_and_track_delete_are_scoped() {
    use crate::scenes::launcher::cell;
    use egui::{Event, Key, Modifiers};
    let mut app = clip_app();
    let ctx = egui::Context::default();
    let now = Instant::now();
    settle_drawers(&mut app, &ctx, now);
    let rect = |name, index: usize| {
        ctx.data(|d| d.get_temp::<Rect>(egui::Id::new((name, index))))
            .unwrap()
    };
    let click = |app: &mut SymphosApp, pos| {
        workspace_frame(
            app,
            &ctx,
            now,
            vec![Event::PointerMoved(pos), button(pos, true)],
        );
        workspace_frame(app, &ctx, now, vec![button(pos, false)]);
        let action = app.pending_scene.take().unwrap();
        app.scene_action(action);
    };
    let source = rect("scene-slot", 0);
    let transport = source.left_center() + egui::vec2(12., 0.);
    click(&mut app, transport);
    assert!(!app.panes[0].is_frozen());
    click(&mut app, rect("scene-slot", cell(0, 1)).center());
    assert!(app.track_blank(0));
    assert!(!app.scenes.launcher.as_ref().unwrap().playing(1));
    click(&mut app, transport);
    assert!(!app.track_blank(0));
    assert!(app.scenes.launcher.as_ref().unwrap().playing(1));
    assert!(!app.panes[0].is_frozen());
    let dest = rect("scene-slot", cell(0, 2)).center();
    for (pos, pressed) in [
        (source.center(), Some(true)),
        (dest, None),
        (dest, Some(false)),
    ] {
        let mut events = vec![
            Event::ModifiersChanged(Modifiers::ALT),
            Event::PointerMoved(pos),
        ];
        if let Some(pressed) = pressed {
            events.push(Event::PointerButton {
                pos,
                pressed,
                button: egui::PointerButton::Primary,
                modifiers: Modifiers::ALT,
            });
        }
        workspace_frame(&mut app, &ctx, now, events);
    }
    let action = app.pending_scene.take().unwrap();
    app.scene_action(action);
    let grid = app.scenes.launcher.as_ref().unwrap();
    assert_eq!(grid.clips.len(), 2);
    assert_eq!(grid.at_slot(0).unwrap().id, 1);
    assert_eq!(grid.at_slot(cell(0, 2)).unwrap().name, "Scene 3");
    settle_drawers(&mut app, &ctx, now);
    click(&mut app, rect("scene-track", 0).center());
    workspace_frame(
        &mut app,
        &ctx,
        now,
        vec![Event::Key {
            key: Key::Backspace,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
    );
    assert!(app.tiles.is_none());
    assert!(app.scenes.launcher.as_ref().unwrap().tracks.is_empty());
    app.undo_edit(false);
    assert_eq!(app.scenes.launcher.as_ref().unwrap().clips.len(), 2);
    assert_eq!(app.track_pane(0), Some(0));
}

#[test]
fn scene_clip_header_close_keeps_live_instrument_and_reopens_after_save() {
    use crate::scenes::{Action, ClipCommand};
    let mut app = clip_app();
    let ctx = egui::Context::default();
    let now = Instant::now();
    app.scene_action(Action::Clip(1, ClipCommand::Duplicate));
    app.ensure_mix_layers();
    app.panes[0].layer.as_mut().unwrap().opacity = 0.37;
    let target = app.panes[0].target_context();
    app.scene_macros.slots_for_mut(&target)[0].depth = 0.47;
    let state = app.panes[0].snapshot();
    app.appearance.pane_headers_on_hover = false;
    settle_drawers(&mut app, &ctx, now);
    let close = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("close-pane", 0usize))))
        .unwrap()
        .center();
    workspace_frame(
        &mut app,
        &ctx,
        now,
        vec![egui::Event::PointerMoved(close), button(close, true)],
    );
    workspace_frame(&mut app, &ctx, now, vec![button(close, false)]);
    assert!(app.canvas_layout().is_none());
    assert_eq!(app.track_pane(0), Some(0));
    assert_eq!(app.scenes.launcher.as_ref().unwrap().clips.len(), 2);
    assert!(app.panes[0].snapshot() == state);
    assert_eq!(layers::stack(&app.panes, &app.open_panes()), [0]);
    app.scene_action(Action::Row(0));
    assert!(app.canvas_layout().is_none());
    app.scene_action(Action::Row(1));
    assert_eq!(app.scene_macros.slots_for(&target)[0].depth, 0.47);
    app.add_component(ModuleKind::Sphere, 0, Edge::Right);
    app.ensure_launcher();
    assert_eq!(app.canvas_layout(), Some(Tile::Pane(1)));
    let path = std::env::temp_dir().join(format!("symphos-hidden-{}.symphos", std::process::id()));
    app.save_project(&ctx, &path);
    app.finish_save(&ctx);
    assert!(path.exists());
    app.scene_action(Action::DeleteTrack(0));
    app.open_project(&path);
    let _ = std::fs::remove_file(path);
    assert_eq!(app.canvas_layout(), Some(Tile::Pane(1)));
    app.scene_action(Action::SelectTrack(0));
    assert_eq!(app.canvas_layout().unwrap().ids(), [0, 1]);
    assert_eq!(app.panes[0].instance_id(), state.instance_id);
    assert!(app.panes[0].layer == state.layer);
    assert_eq!(app.scene_macros.slots_for(&target)[0].depth, 0.47);
    app.close_pane(0);
    app.scene_action(Action::Launch(1));
    assert_eq!(app.canvas_layout().unwrap().ids(), [0, 1]);
    assert_eq!(app.open_panes().len(), 2);
}

#[test]
fn hidden_panes_keep_original_split_and_visible_dividers_resize_the_right_section() {
    let mut app = app();
    app.close_pane(0);
    let visible = app.canvas_layout().unwrap().ids();
    assert_eq!(visible, [1, 2, 3]);
    app.tiles
        .as_mut()
        .unwrap()
        .set_visible_fraction(&[], 0.43, &visible);
    let Some(Tile::Split { fraction, .. }) = app.canvas_layout() else {
        panic!()
    };
    assert_eq!(fraction, 0.43);
    app.reveal_pane(0);
    let Some(Tile::Split { fraction, .. }) = app.canvas_layout() else {
        panic!()
    };
    assert_eq!(fraction, 0.62);
}

#[test]
fn master_drag_moves_sparse_selection_and_option_inserts_independent_copies() {
    use crate::scenes::{Action, launcher::cell};
    use egui::{Event, Modifiers};
    let mut app = clip_app();
    let ctx = egui::Context::default();
    let now = Instant::now();
    app.scene_action(Action::Instrument(ModuleKind::Sphere, cell(1, 2)));
    for (r, name) in ["A", "B", "C", "D", "E"].into_iter().enumerate() {
        app.scene_action(Action::RenameRow(r, name.into()));
    }
    app.scene_action(Action::RowColor(2, Some([7, 8, 9])));
    app.sync_playing_clips();
    let original = app.scenes.launcher.clone().unwrap();
    settle_drawers(&mut app, &ctx, now);
    let center = |r: usize| {
        ctx.data(|d| d.get_temp::<Rect>(egui::Id::new(("launch-row", r))))
            .unwrap()
            .center()
    };
    let gesture = |app: &mut SymphosApp, from: usize, to: Pos2, modifiers: Modifiers| {
        for (pos, pressed) in [(center(from), Some(true)), (to, None), (to, Some(false))] {
            let mut events = vec![Event::ModifiersChanged(modifiers), Event::PointerMoved(pos)];
            if let Some(pressed) = pressed {
                events.push(Event::PointerButton {
                    pos,
                    pressed,
                    button: egui::PointerButton::Primary,
                    modifiers,
                });
            }
            workspace_frame(app, &ctx, now, events);
            if let Some(action) = app.pending_scene.take() {
                assert!(!matches!(action, Action::Row(_)));
                app.scene_action(action);
            }
        }
        workspace_frame(app, &ctx, now, vec![]);
    };
    let names = |app: &SymphosApp, n| {
        (0..n)
            .map(|r| {
                app.scenes
                    .launcher
                    .as_ref()
                    .unwrap()
                    .master_row(r)
                    .unwrap()
                    .name
                    .as_str()
            })
            .collect::<String>()
    };
    gesture(&mut app, 0, center(0), Modifiers::COMMAND);
    gesture(&mut app, 2, center(2), Modifiers::SHIFT);
    assert_eq!(app.scene_library.row_selection.rows, [0, 1, 2]);
    gesture(&mut app, 1, center(1), Modifiers::COMMAND);
    assert_eq!(app.scene_library.row_selection.rows, [0, 2]);
    gesture(&mut app, 0, center(3) + egui::vec2(0., 6.), Modifiers::NONE);
    assert_eq!(names(&app, 5), "BDACE");
    assert_eq!(app.scene_library.row_selection.rows, [2, 3]);
    let grid = app.scenes.launcher.as_ref().unwrap();
    assert!(grid.tracks == original.tracks);
    assert!(grid.at_slot(cell(0, 2)) == original.at_slot(cell(0, 0)));
    assert!(grid.at_slot(cell(1, 3)) == original.at_slot(cell(1, 2)));
    assert!(grid.master_row(3) == original.master_row(2));
    app.undo_edit(false);
    workspace_frame(&mut app, &ctx, now, vec![]);
    assert_eq!(names(&app, 5), "ABCDE");
    assert_eq!(app.scene_library.row_selection.rows, [0, 2]);
    app.undo_edit(true);
    workspace_frame(&mut app, &ctx, now, vec![]);
    assert_eq!(app.scene_library.row_selection.rows, [2, 3]);
    gesture(&mut app, 3, center(0) - egui::vec2(0., 6.), Modifiers::ALT);
    assert_eq!(names(&app, 7), "ACBDACE");
    assert_eq!(app.scene_library.row_selection.rows, [0, 1]);
    assert_eq!(app.focused_row(&ctx), Some(1));
    let grid = app.scenes.launcher.as_ref().unwrap();
    assert_eq!(grid.display_rows(), 10);
    assert!(grid.tracks == original.tracks);
    for c in 0..2 {
        let mut copy = grid.at_slot(cell(c, c)).unwrap().clone();
        let source = grid.at_slot(cell(c, c + 4)).unwrap();
        assert_ne!(copy.id, source.id);
        copy.id = source.id;
        assert!(copy == *source);
        assert!(grid.at_slot(cell(c, 1 - c)).is_none());
    }
    gesture(&mut app, 5, center(1) - egui::vec2(0., 6.), Modifiers::NONE);
    assert_eq!(names(&app, 7), "ACCBDAE");
    assert_eq!(app.scene_library.row_selection.rows, [1]);
    assert!(app.scenes.valid());
}

#[test]
fn master_group_keyboard_edits_keep_gaps_and_respect_capacity() {
    use crate::scenes::{
        Action, RowCommand,
        launcher::{ROWS, cell},
    };
    use egui::{Event, Key, Modifiers};
    let mut app = clip_app();
    let ctx = egui::Context::default();
    let now = Instant::now();
    app.scene_action(Action::Instrument(ModuleKind::Sphere, cell(1, 1)));
    app.scene_action(Action::RenameRow(2, "Verse".into()));
    settle_drawers(&mut app, &ctx, now);
    let pos = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("launch-row", 0usize))))
        .unwrap()
        .center();
    for pressed in [true, false] {
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![Event::PointerMoved(pos), button(pos, pressed)],
        );
    }
    let action = app.pending_scene.take().unwrap();
    app.scene_action(action);
    let key = |app: &mut SymphosApp, key, modifiers| {
        for pressed in [true, false] {
            workspace_frame(
                app,
                &ctx,
                now,
                vec![
                    Event::ModifiersChanged(modifiers),
                    Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers,
                    },
                ],
            );
        }
    };
    key(&mut app, Key::ArrowDown, Modifiers::SHIFT);
    assert_eq!(app.scene_library.row_selection.rows, [0, 1]);
    key(&mut app, Key::D, Modifiers::COMMAND);
    assert_eq!(app.scene_library.row_selection.rows, [2, 3]);
    let grid = app.scenes.launcher.as_ref().unwrap();
    assert_eq!(grid.display_rows(), 10);
    assert!(grid.playing(grid.at_slot(cell(1, 3)).unwrap().id));
    assert!(app.track_blank(0));
    assert_eq!(grid.master_row(4).unwrap().name, "Verse");
    key(&mut app, Key::ArrowDown, Modifiers::COMMAND);
    assert_eq!(app.scene_library.row_selection.rows, [3, 4]);
    app.scene_action(Action::RowColor(3, Some([3, 2, 1])));
    key(&mut app, Key::X, Modifiers::COMMAND);
    assert_eq!(app.scenes.launcher.as_ref().unwrap().display_rows(), 8);
    key(&mut app, Key::V, Modifiers::COMMAND);
    assert_eq!(app.scene_library.row_selection.rows, [4, 5]);
    let grid = app.scenes.launcher.as_ref().unwrap();
    assert!((4..=5).all(|r| grid.master_row(r).unwrap().color == Some([3, 2, 1])));
    app.scene_action(Action::RenameRow(ROWS - 2, "Finale".into()));
    let before = app.scenes.launcher.clone();
    app.scene_action(Action::EditRow(
        4,
        RowCommand::Drop {
            boundary: 0,
            copy: true,
        },
    ));
    assert!(app.scenes.launcher == before);
    assert!(app.storage.notice.as_deref().unwrap().contains("64"));
    key(&mut app, Key::A, Modifiers::COMMAND);
    assert_eq!(app.scene_library.row_selection.rows.len(), ROWS - 1);
    key(&mut app, Key::Backspace, Modifiers::NONE);
    assert_eq!(app.scenes.launcher.as_ref().unwrap().display_rows(), 1);
    app.undo_edit(false);
    assert!(app.scenes.launcher == before);
    assert!(app.scenes.valid());
}

#[test]
fn master_launch_waits_for_one_global_boundary_even_for_empty_and_overridden_slots() {
    use crate::scenes::{
        Action,
        launch::{Animation, Grid},
        launcher::cell,
    };
    let mut app = clip_app();
    app.scene_action(Action::Instrument(ModuleKind::Sphere, cell(1, 0)));
    app.scene_action(Action::Instrument(ModuleKind::Waterfall, cell(2, 0)));
    app.scene_action(Action::CopyTo(1, cell(0, 1)));
    app.scene_action(Action::Instrument(ModuleKind::Sphere, cell(1, 1)));
    app.scene_action(Action::Row(0));
    let grid = app.scenes.launcher.as_mut().unwrap();
    let a = grid.at_slot(cell(0, 1)).unwrap().id;
    let b = grid.at_slot(cell(1, 1)).unwrap().id;
    grid.clip_mut(a).unwrap().launch.grid = Some(Grid::Immediate);
    grid.clip_mut(b).unwrap().launch.grid = Some(Grid::FourBars);
    grid.clip_mut(b).unwrap().launch.animation = Some(Animation::default());
    let start = Instant::now();
    app.studio.transport.grid = Grid::Bar;
    app.advance_transport(start);
    app.scene_action(Action::Row(1));
    assert_eq!(app.studio.transport.queued_row(), Some(1));
    app.advance_transport(start + Duration::from_millis(1999));
    let grid = app.scenes.launcher.as_ref().unwrap();
    assert!(grid.playing(1) && !grid.playing(b) && !app.track_blank(2));
    app.advance_transport(start + Duration::from_millis(2001));
    let grid = app.scenes.launcher.as_ref().unwrap();
    assert!(grid.playing(a) && grid.playing(b) && app.track_blank(2));
    assert!(app.panes[1].animation_progress().is_some());
    assert!(app.studio.transport.queued(grid).is_empty());
    app.scene_action(Action::Row(0));
    app.scene_action(Action::Launch(a));
    assert!(app.studio.transport.queued_row().is_none());
    app.advance_transport(start + Duration::from_millis(4001));
    let grid = app.scenes.launcher.as_ref().unwrap();
    assert!(grid.playing(a) && !grid.playing(b) && !app.track_blank(2));
    app.scene_action(Action::Launch(b));
    app.advance_transport(start + Duration::from_millis(6001));
    assert!(!app.scenes.launcher.as_ref().unwrap().playing(b));
    app.studio.transport.cancel();
    app.advance_transport(start + Duration::from_secs(9));
    assert!(!app.scenes.launcher.as_ref().unwrap().playing(b));
}

#[test]
fn clip_timing_and_animate_survive_duplication_and_project_save() {
    use crate::scenes::{
        Action,
        launch::{Animation, Curve, Grid, Launch, Scope},
        launcher::cell,
    };
    let mut app = clip_app();
    let launch = Launch {
        follow: None,
        grid: Some(Grid::Beat),
        animation: Some(Animation {
            beats: true,
            duration: 2.,
            scope: Scope::Parameters,
            curve: Curve::EaseOut,
        }),
    };
    app.scenes
        .launcher
        .as_mut()
        .unwrap()
        .clip_mut(1)
        .unwrap()
        .launch = launch;
    app.scene_action(Action::CopyTo(1, cell(0, 1)));
    let ctx = egui::Context::default();
    app.sidebar_open = true;
    settle_drawers(&mut app, &ctx, Instant::now());
    let frame = workspace_frame(&mut app, &ctx, Instant::now(), vec![]);
    for label in ["Sync", "Now", "Animate", "Duration", "Easing"] {
        assert!(
            frame
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == label)),
            "missing {label}"
        );
    }
    let path = std::env::temp_dir().join(format!(
        "symphos-clip-launch-{}.symphos",
        std::process::id()
    ));
    crate::project::Project::capture(app.workspace(&ctx))
        .save(&path)
        .unwrap();
    let mut reopened = clip_app();
    reopened.open_project(&path);
    std::fs::remove_file(&path).unwrap();
    let grid = reopened.scenes.launcher.as_ref().unwrap();
    for r in [0, 1] {
        assert_eq!(grid.at_slot(cell(0, r)).unwrap().launch, launch);
    }
}

#[test]
fn compact_transport_opens_timing_menu_and_changes_launch_grid() {
    let mut app = clip_app();
    let ctx = egui::Context::default();
    app.theme = crate::theme::ThemeChoice::Live.resolve(&app.theme);
    apply_style(&ctx, &app.theme);
    let now = Instant::now();
    settle_drawers(&mut app, &ctx, now);
    let label = |frame: &egui::FullOutput, value: &str| {
        frame.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.job.text == value => {
                Some(Rect::from_min_size(t.pos, t.galley.size()))
            }
            _ => None,
        })
    };
    let mut frame = workspace_frame(&mut app, &ctx, now, vec![]);
    for value in ["Now", "1 bar"] {
        let item = label(&frame, value).unwrap_or_else(|| panic!("missing {value}"));
        assert!(item.height() <= 16., "{value} {item:?}");
        let pos = item.center();
        workspace_frame(&mut app, &ctx, now, vec![egui::Event::PointerMoved(pos)]);
        workspace_frame(&mut app, &ctx, now, vec![button(pos, true)]);
        workspace_frame(&mut app, &ctx, now, vec![button(pos, false)]);
        frame = workspace_frame(&mut app, &ctx, now, vec![]);
    }
    assert_eq!(app.studio.transport.grid, crate::scenes::launch::Grid::Bar);
    assert!(label(&frame, "1 bar").unwrap().bottom() <= workspace_ui::NAV_HEIGHT);
    assert!(label(&frame, "4 bars").is_none());
}

#[test]
fn clip_follow_starts_at_quantized_launch_skips_gaps_and_yields_to_manual_override() {
    use crate::scenes::{
        Action,
        launch::{Follow, Grid},
        launcher::cell,
    };
    let mut app = clip_app();
    app.scene_action(Action::CopyTo(1, cell(0, 2)));
    let grid = app.scenes.launcher.as_mut().unwrap();
    let second = grid.at_slot(cell(0, 2)).unwrap().id;
    grid.clip_mut(1).unwrap().launch.follow = Some(Follow {
        bars: 1,
        ..Default::default()
    });
    let start = Instant::now();
    app.advance_transport(start);
    app.studio.transport.grid = Grid::Bar;
    app.scene_action(Action::Launch(1));
    app.advance_transport(start + Duration::from_millis(2050));
    app.advance_transport(start + Duration::from_millis(3999));
    assert!(app.scenes.launcher.as_ref().unwrap().playing(1));
    app.advance_transport(start + Duration::from_millis(4001));
    assert!(app.scenes.launcher.as_ref().unwrap().playing(second));
    app.studio.transport.grid = Grid::Immediate;
    app.scene_action(Action::Launch(1));
    app.scene_action(Action::LaunchEmpty(cell(0, 1)));
    app.advance_transport(start + Duration::from_secs(7));
    assert!(app.track_blank(0));
}

#[test]
fn master_follow_overrides_clip_actions_and_clears_empty_tracks() {
    use crate::scenes::{
        Action,
        launch::{Follow, Step},
        launcher::cell,
    };
    let mut app = clip_app();
    app.scene_action(Action::Instrument(ModuleKind::Sphere, cell(1, 0)));
    app.scene_action(Action::CopyTo(1, cell(0, 1)));
    let grid = app.scenes.launcher.as_mut().unwrap();
    let second = grid.at_slot(cell(0, 1)).unwrap().id;
    grid.clip_mut(1).unwrap().launch.follow = Some(Follow {
        bars: 0,
        beats: 1,
        a: Step::Stop,
        ..Default::default()
    });
    grid.edit_row(0, |r| {
        r.follow = Some(Follow {
            bars: 1,
            chance: 0,
            b: Step::Next,
            ..Default::default()
        })
    });
    let start = Instant::now();
    app.advance_transport(start);
    app.scene_action(Action::Row(0));
    app.advance_transport(start + Duration::from_secs(1));
    assert!(app.scenes.launcher.as_ref().unwrap().playing(1));
    app.advance_transport(start + Duration::from_millis(2001));
    assert!(app.scenes.launcher.as_ref().unwrap().playing(second));
    assert!(app.track_blank(1));
    assert!(app.scenes.valid());
}

#[test]
fn map_mode_learns_grid_from_one_note_and_runs_fixed_pads_and_master() {
    use crate::{
        midi::{
            remote::{self, Learn, Target},
            test_snapshot,
        },
        scenes::{Action, launcher::cell},
    };
    let mut app = clip_app();
    let ctx = egui::Context::default();
    app.scene_action(Action::CopyTo(1, cell(0, 1)));
    app.scene_action(Action::Row(0));
    let mut bytes = vec![];
    app.toggle_midi_map(&ctx);
    app.remote_input(&test_snapshot(&bytes));
    for (choice, note) in [
        (
            Learn::Grid {
                stride: 10,
                bottom: true,
            },
            11,
        ),
        (Learn::Remote(Target::Row(0)), 89),
    ] {
        remote::choose(&ctx, choice);
        app.accept_map_click(&ctx);
        bytes.extend([0x92, note, 100]);
        app.remote_input(&test_snapshot(&bytes));
    }
    assert_eq!(app.scenes.remote.len(), 65);
    assert!(app.scenes.valid());
    assert!(app.scenes.launcher.as_ref().unwrap().playing(1));
    app.toggle_midi_map(&ctx);
    for (note, row) in [(71, Some(1)), (61, None), (89, Some(0))] {
        bytes.extend([0x92, note, 100, 0x82, note, 0]);
        app.remote_input(&test_snapshot(&bytes));
        let grid = app.scenes.launcher.as_ref().unwrap();
        if let Some(r) = row {
            assert!(grid.playing(grid.at_slot(cell(0, r)).unwrap().id))
        } else {
            assert!(app.track_blank(0))
        }
    }
    let loaded: crate::scenes::Book =
        serde_json::from_slice(&serde_json::to_vec(&app.scenes).unwrap()).unwrap();
    assert_eq!(loaded.remote, app.scenes.remote);
    app.toggle_midi_map(&ctx);
    remote::choose(&ctx, Learn::Remote(Target::Row(0)));
    app.accept_map_click(&ctx);
    app.remove_selected_mapping();
    assert_eq!(app.scenes.remote.len(), 64);
}

#[test]
fn history_only_detaches_the_clip_being_edited() {
    use crate::scenes::{Action, launcher::cell};
    let mut app = clip_app();
    app.scene_action(Action::CopyTo(1, cell(0, 1)));
    app.sync_playing_clips();
    let before = app.scenes.launcher.clone().unwrap();
    app.sync_playing_clips();
    let grid = app.scenes.launcher.as_mut().unwrap();
    assert!(std::sync::Arc::ptr_eq(&before.clips[0], &grid.clips[0]));
    grid.clip_mut(1).unwrap().note = "Live edit".into();
    assert!(!std::sync::Arc::ptr_eq(&before.clips[0], &grid.clips[0]));
    assert!(std::sync::Arc::ptr_eq(&before.clips[1], &grid.clips[1]));
    assert_ne!(before.clip(1).unwrap().note, "Live edit");
}

#[test]
fn edits_during_save_remain_dirty_and_do_not_leak_into_snapshot() {
    use crate::scenes::Action;
    let mut app = clip_app();
    let ctx = egui::Context::default();
    let dir = std::env::temp_dir().join(format!("symphos-save-worker-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    app.storage.dir = dir.clone();
    let file = dir.join("snapshot.symphos.json");
    app.scene_action(Action::RenameRow(0, "Snapshot".into()));
    app.save_project(&ctx, &file);
    app.scene_action(Action::RenameRow(0, "Still editing".into()));
    app.finish_save(&ctx);
    assert!(app.project_changed(&ctx));
    let project = crate::project::Project::open(&file).unwrap();
    assert_eq!(
        project.scenes.launcher.unwrap().master_row(0).unwrap().name,
        "Snapshot"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn command_m_arms_slot_without_launching_and_delete_only_unmaps() {
    use crate::midi::{remote::Target, test_snapshot};
    use crate::scenes::launcher::cell;
    let mut app = clip_app();
    let ctx = egui::Context::default();
    let now = Instant::now();
    settle_drawers(&mut app, &ctx, now);
    let pos = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("scene-slot", cell(0, 1)))))
        .unwrap()
        .center();
    let key = |key, modifiers| egui::Event::Key {
        key,
        physical_key: None,
        modifiers,
        pressed: true,
        repeat: false,
    };
    workspace_frame(
        &mut app,
        &ctx,
        now,
        vec![key(egui::Key::M, egui::Modifiers::COMMAND)],
    );
    assert!(app.studio.remote.active);
    app.remote_input(&test_snapshot(&[]));
    workspace_frame(
        &mut app,
        &ctx,
        now,
        vec![egui::Event::PointerMoved(pos), button(pos, true)],
    );
    workspace_frame(&mut app, &ctx, now, vec![button(pos, false)]);
    app.accept_map_click(&ctx);
    app.remote_input(&test_snapshot(&[0x90, 36, 127]));
    assert!(app.pending_scene.is_none());
    assert_eq!(app.scenes.remote[0].target, Target::Pad(0, 1));
    workspace_frame(
        &mut app,
        &ctx,
        now,
        vec![key(egui::Key::Delete, egui::Modifiers::NONE)],
    );
    assert!(app.scenes.remote.is_empty());
    assert!(app.scenes.launcher.as_ref().unwrap().playing(1));
}

#[test]
fn midi_bank_and_cc_switches_respect_edges_and_quantization() {
    use crate::midi::{
        remote::{self, Control, Learn, Target},
        test_snapshot,
    };
    use crate::scenes::{Action, launch::Grid, launcher::cell};
    let mut app = clip_app();
    let ctx = egui::Context::default();
    app.scene_action(Action::CopyTo(1, cell(0, 8)));
    app.scene_action(Action::Row(0));
    app.ensure_mix_layers();
    let owner = Some(app.panes[0].instance_id().to_owned());
    let mute = Target::Mix(owner.clone(), Control::Mute);
    assert_eq!(
        serde_json::from_str::<Control>(r#""Visible""#).unwrap(),
        Control::Mute
    );
    let mut bytes = vec![];
    app.toggle_midi_map(&ctx);
    app.remote_input(&test_snapshot(&bytes));
    for (target, event) in [
        (mute, [0xb0, 42, 127]),
        (Target::Mix(owner, Control::Solo), [0xb0, 43, 127]),
        (Target::NextBank, [0x90, 36, 100]),
        (Target::Pad(0, 0), [0x90, 37, 100]),
        (Target::Mix(None, Control::Bypass), [0xb0, 41, 127]),
    ] {
        remote::choose(&ctx, Learn::Remote(target));
        app.accept_map_click(&ctx);
        bytes.extend(event);
        app.remote_input(&test_snapshot(&bytes));
    }
    app.toggle_midi_map(&ctx);
    let start = Instant::now();
    app.advance_transport(start);
    app.studio.transport.grid = Grid::Bar;
    bytes.extend([0x90, 36, 127, 37, 127, 0xb0, 41, 127, 41, 99]);
    app.remote_input(&test_snapshot(&bytes));
    assert!(app.scene_macros.master.fx.bypass);
    assert!(app.scenes.launcher.as_ref().unwrap().playing(1));
    app.advance_transport(start + Duration::from_millis(2001));
    let grid = app.scenes.launcher.as_ref().unwrap();
    assert!(grid.playing(grid.at_slot(cell(0, 8)).unwrap().id));
    bytes.extend([0xb0, 42, 127, 42, 98, 43, 127, 43, 80]);
    app.remote_input(&test_snapshot(&bytes));
    let layer = app.panes[0].layer.unwrap();
    assert!(!layer.visible && layer.solo);
    bytes.extend([0xb0, 41, 0, 41, 127]);
    app.remote_input(&test_snapshot(&bytes));
    assert!(!app.scene_macros.master.fx.bypass);
}
