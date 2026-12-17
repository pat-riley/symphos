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
fn layers_and_export_coexist_and_leave_other_docks_reachable() {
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
    click(&mut app, egui::Id::new("test-layers-tool"));
    assert!(
        app.manager.browser_tab == workspace_ui::BrowserTab::Layers && app.manager.library_open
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
    app.manager.browser_tab = workspace_ui::BrowserTab::Layers;
    app.toggle_export();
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
    app.panes[0].layer = Some(Layer {
        opacity: 0.80,
        ..Default::default()
    });
    app.panes[1].layer = Some(Layer {
        scale: 0.76,
        order: 1,
        ..Default::default()
    });
    let mut frame = crate::analysis::test_audio_frame(&[(60., 0.2), (440., 0.1), (5400., 0.04)]);
    for size in [[1440, 900], [900, 680], [640, 510]] {
        let ctx = egui::Context::default();
        apply_style(&ctx, &app.theme);
        app.sidebar_open = size[0] >= 1200;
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
                    app.render_outputs(ui.ctx(), &frame);
                    let rect = ui.available_rect_before_wrap();
                    app.workspace_view(ui, rect, &frame, Instant::now());
                },
            );
            paint_editor(&state, &ctx, &screen, &view, out);
        }
        let record = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new("test-export-transport")))
            .unwrap();
        assert!(ctx.content_rect().contains_rect(record));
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
            "symphos-export-{}-{}.png",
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

fn paint_editor(
    state: &eframe::egui_wgpu::RenderState,
    ctx: &egui::Context,
    screen: &eframe::egui_wgpu::ScreenDescriptor,
    view: &eframe::egui_wgpu::wgpu::TextureView,
    mut out: egui::FullOutput,
) {
    use eframe::egui_wgpu::wgpu;
    let device = &state.device;
    let jobs = ctx.tessellate(out.shapes, 1.);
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
