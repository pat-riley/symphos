//! Run in a dedicated test process. This exercises the same bounded video
//! queues, audio tap, scene transitions, GPU and encoder used by Export.
use super::{tests::block_on, *};
use crate::{
    analysis::{AnalysisSettings, Analyzer},
    layers::Blend,
    modules::{ModuleKind, ModuleSettings},
    recording::{Recorder, audio},
    theme::AppTheme,
};
use std::time::{Duration, Instant};

// Deterministic stereo test score with bass hits, bright plucks and a moving pad.
fn sample(n: usize) -> [f32; 2] {
    use std::f32::consts::TAU;
    let t = n as f32 / 48000.;
    let beat = t % 0.5;
    let step = t % 0.125;
    let pitch = [146.83, 174.61, 220., 261.63][(t as usize / 2) % 4];
    let note = pitch * [2., 3., 4., 6., 5., 4., 3., 6.][(t * 8.) as usize % 8];
    let hit = (TAU * (48. * beat + 2.6 * (1. - (-42. * beat).exp()))).sin() * (-13. * beat).exp();
    let bass = (TAU * pitch * 0.5 * beat).sin() * (-4. * beat).exp();
    let env = (1. - (-850. * step).exp()) * (-28. * step).exp();
    let bell = env * ((TAU * note * step).sin() + 0.3 * (TAU * 2.01 * note * step).sin());
    let pad = (TAU * pitch * t).sin() + (TAU * pitch * 1.5 * t).sin();
    let pan = 0.4 * (TAU * t / 3.).sin();
    let body =
        0.37 * hit + 0.2 * bass + 0.06 * pad * (std::f32::consts::PI * (t % 2.) / 2.).sin().powi(2);
    let volume = ((8. - t) * 4.).clamp(0., 1.);
    [
        body + 0.14 * bell * (1. + pan),
        body + 0.14 * bell * (1. - pan),
    ]
    .map(|v| v * volume)
}

#[test]
#[ignore = "Metal and AVFoundation, uses the process-wide audio tap"]
fn live_scene_mix_to_mp4() {
    movie([1920, 1080], "mix", false);
}

#[test]
#[ignore = "Metal and AVFoundation, uses the process-wide audio tap"]
fn live_scene_portrait_to_mp4() {
    movie([1080, 1920], "portrait", false);
}

#[test]
#[ignore = "Metal and AVFoundation, uses the process-wide audio tap"]
fn live_scene_native_to_mp4() {
    movie([1920, 1080], "native", true);
}

#[test]
#[ignore = "Metal and AVFoundation, uses the process-wide audio tap"]
fn live_master_fx_to_mp4() {
    movie([1920, 1080], "master", false);
}

fn performance_grade() -> crate::layers::Master {
    let mut master = crate::layers::Master::default();
    master.fx.bloom = 0.28;
    master.fx.vignette = 0.38;
    master.fx.saturation = 1.17;
    master
}

fn movie(size: [u32; 2], name: &str, native: bool) {
    let state = block_on(egui_wgpu::RenderState::create(
        &Default::default(),
        &wgpu::Instance::default(),
        None,
        Default::default(),
    ))
    .unwrap();
    let scope = state.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut recorder = Recorder::new(Some(state.clone()));
    let fps = 120;
    recorder.fps = fps;
    recorder.size = size;
    recorder.native_effects = native;
    let path = std::env::temp_dir().join(format!("symphos-live-{name}-{}.mp4", std::process::id()));
    let theme = AppTheme::default();
    let mut panes = demo_panes();
    let master = if name == "master" {
        performance_grade()
    } else {
        Default::default()
    };
    let settings = AnalysisSettings {
        fft_size: 4096,
        ..Default::default()
    };
    let mut analyzer = Analyzer::new(settings.fft_size, settings.window);
    let mut ring = vec![[0., 0.]; settings.fft_size];
    let mut cursor = 0;
    let frame = crate::analysis::test_audio_frame(&[(80., 0.22), (330., 0.15)]);
    recorder.start(path.clone(), 48000).unwrap();
    let session = recorder.session.as_mut().unwrap();
    let background = Background::default();
    let mut scene = Scene {
        master,
        panes: &mut panes,
        single: Some(0),
        layers: &[],
        background,
    };
    let timeout = Instant::now() + Duration::from_secs(10);
    while !session.armed {
        assert!(Instant::now() < timeout);
        session.last_ui_frame = None;
        Recorder::render_session(session, fps, 0, &mut scene, &frame, &theme, true);
        std::thread::yield_now();
    }
    let tap = audio::current().unwrap();
    let start = session.started;
    let frames = fps * 8;
    for i in 1..=frames {
        let chunk: Vec<_> = ((i as usize - 1) * 400..i as usize * 400)
            .map(sample)
            .collect();
        for &v in &chunk {
            ring[cursor] = v;
            cursor = (cursor + 1) % ring.len();
        }
        let frame = analyzer.analyze(&ring, cursor, 48000, 2, &settings, i as u64 + 1, 0);
        let deadline = start + Duration::from_secs_f64(i as f64 / fps as f64);
        std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
        tap.submit(chunk, 48000);
        if i == frames {
            break;
        }
        for pane in &mut panes {
            pane.ingest_input(&[], &frame);
        }
        let t = i as f32 / fps as f32;
        if i == fps * 2 || i == fps * 6 {
            session.output.transition(0.5);
        }
        let ending = ((8.0 - t) * 2.0).clamp(0., 1.);
        let front = panes[1].layer.as_mut().unwrap();
        front.scale = if t < 4. {
            0.55 + 0.26 * (t - 2.)
        } else {
            1.1 - 0.14 * (t - 6.)
        };
        front.opacity = ending;
        panes[0].layer.as_mut().unwrap().opacity = 0.65 * ending;
        let (single, layers): (Option<usize>, &[usize]) = match i / fps {
            0 | 1 => (Some(0), &[]),
            4 | 5 => (Some(2), &[]),
            _ => (None, &[0, 1]),
        };
        let mut scene = Scene {
            master,
            panes: &mut panes,
            single,
            layers,
            background,
        };
        Recorder::render_session(session, fps, u64::from(i), &mut scene, &frame, &theme, true);
        session.output.poll();
    }
    let stats = session.stats.clone();
    recorder.stop();
    state
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .unwrap();
    let result = recorder
        .session
        .as_ref()
        .unwrap()
        .result
        .recv_timeout(Duration::from_secs(35))
        .unwrap()
        .unwrap();
    eprintln!("Saved {} · {}", result.path.display(), result.summary);
    assert!(block_on(scope.pop()).is_none());
    assert!(stats.frames.load(Ordering::Relaxed) > 0);
    assert_eq!(stats.audio_frames.load(Ordering::Relaxed), 48000 * 8);
    assert_eq!(stats.audio_dropped.load(Ordering::Relaxed), 0);
    assert!(path.metadata().unwrap().len() > 50000);
}

#[test]
#[ignore = "needs a GPU for transition pixel readback"]
fn frozen_scene_fades_to_live_color_and_cuts_cleanly() {
    use crate::background::Mode;
    let state = block_on(egui_wgpu::RenderState::create(
        &Default::default(),
        &wgpu::Instance::default(),
        None,
        Default::default(),
    ))
    .unwrap();
    let mut output = Output::new(state.clone(), [82, 64], 120);
    let frame = crate::analysis::test_audio_frame(&[]);
    let theme = AppTheme::default();
    let stats = Arc::new(Stats::default());
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let render = |output: &mut Output, color: [u8; 3], master| {
        let mut scene = Scene {
            master,
            panes: &mut [],
            single: None,
            layers: &[],
            background: Background {
                mode: Mode::Color,
                start: color,
                ..Default::default()
            },
        };
        output.draw_scene(&mut scene, &frame, &theme, true, 0., Some(&tx), &stats);
        state
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let video = rx.recv_timeout(Duration::from_secs(3)).unwrap();
        let pixels = video.pixels.packed(82);
        assert_eq!(pixels.len(), 82 * 64 * 4);
        // The final pixel also checks the padding on non-aligned readbacks.
        let [b, g, r, a] = pixels.as_chunks::<4>().0.last().copied().unwrap();
        assert_eq!(a, 255);
        [r, g, b]
    };
    let draw = |out: &mut Output, color| render(out, color, Default::default());
    let mut master = crate::layers::Master {
        level: 0.5,
        ..Default::default()
    };
    assert_eq!(render(&mut output, [200, 100, 50], master), [100, 50, 25]);
    master.level = 1.;
    master.fx.saturation = 0.;
    let gray = render(&mut output, [200, 100, 50], master);
    assert_eq!(gray, [gray[0]; 3]);
    master.fx.bloom = 1.;
    master.fx.grain = 0.1;
    assert!(render(&mut output, [190, 190, 190], master)[0] > 215);
    master.fx.bypass = true;
    assert_eq!(
        render(&mut output, [190, 150, 110], master),
        [190, 150, 110]
    );
    assert_eq!(draw(&mut output, [246, 0, 0]), [246, 0, 0]);
    output.transition(100.);
    output.fade.as_mut().unwrap().start = Instant::now() - Duration::from_secs(50);
    let midway = draw(&mut output, [0, 0, 222]);
    assert!(
        midway[0].abs_diff(123) < 3 && midway[1] == 0 && midway[2].abs_diff(111) < 3,
        "{midway:?}"
    );
    output.fade.as_mut().unwrap().start = Instant::now() - Duration::from_secs(101);
    assert_eq!(draw(&mut output, [0, 190, 0]), [0, 190, 0]);
    assert!(output.fade.is_none());
    output.transition(1.);
    output.transition(0.);
    assert_eq!(draw(&mut output, [23, 45, 67]), [23, 45, 67]);
    // Verify an image channel against known pixels, including alpha at the
    // letterbox and Multiply over the background at half opacity.
    let mut pane = ModulePane::new(ModuleKind::Tunnel);
    pane.layer_image = Some(crate::media::tests::image("bars.png"));
    pane.layer = Some(Layer {
        blend: Blend::Multiply,
        opacity: 0.5,
        ..Default::default()
    });
    let mut scene = Scene {
        master: Default::default(),
        panes: std::slice::from_mut(&mut pane),
        single: None,
        layers: &[0],
        background: Background {
            mode: Mode::Color,
            start: [200, 120, 100],
            ..Default::default()
        },
    };
    output.draw_scene(&mut scene, &frame, &theme, true, 0., Some(&tx), &stats);
    state
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .unwrap();
    let pixels = rx
        .recv_timeout(Duration::from_secs(3))
        .unwrap()
        .pixels
        .packed(82);
    let bgra = pixels.as_chunks::<4>().0;
    assert_eq!(bgra[0], [100, 120, 200, 255]);
    assert_eq!(bgra[32 * 82 + 5], [50, 60, 200, 255]);
    assert_eq!(bgra[32 * 82 + 76], [50, 120, 100, 255]);
    let id = output.id;
    let layer_id = output.planes[0].render.id;
    assert!(output.planes[0].render.still_rendered);
    scene.panes[0].layer.as_mut().unwrap().opacity = 1.;
    output.draw_scene(&mut scene, &frame, &theme, true, 1., Some(&tx), &stats);
    state
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .unwrap();
    let pixels = rx
        .recv_timeout(Duration::from_secs(3))
        .unwrap()
        .pixels
        .packed(82);
    assert_eq!(pixels.as_chunks::<4>().0[32 * 82 + 5], [0, 0, 200, 255]);
    output.configure([164, 128], 60);
    assert_eq!(output.id, id);
    assert_eq!(output.planes[0].render.id, layer_id);
    assert!(!output.planes[0].render.still_rendered);
    output.draw_scene(&mut scene, &frame, &theme, true, 2., Some(&tx), &stats);
    state
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .unwrap();
    let pixels = rx
        .recv_timeout(Duration::from_secs(3))
        .unwrap()
        .pixels
        .packed(164);
    assert_eq!(pixels.len(), 164 * 128 * 4);
    assert_eq!(pixels.as_chunks::<4>().0[64 * 164 + 10], [0, 0, 200, 255]);
}

#[test]
#[ignore = "requires GPU; tests backpressure and resumed readback"]
fn saturated_readbacks_skip_rendering_and_resume_without_sequence_holes() {
    let state = block_on(egui_wgpu::RenderState::create(
        &Default::default(),
        &wgpu::Instance::default(),
        None,
        Default::default(),
    ))
    .unwrap();
    let mut output = Output::new(state.clone(), [82, 64], 120);
    let frame = crate::analysis::test_audio_frame(&[]);
    let theme = AppTheme::default();
    let stats = Arc::new(Stats::default());
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let draw = |output: &mut Output, time, color| {
        output.draw_scene(
            &mut Scene {
                master: Default::default(),
                panes: &mut [],
                single: None,
                layers: &[],
                background: Background {
                    mode: crate::background::Mode::Color,
                    start: color,
                    ..Default::default()
                },
            },
            &frame,
            &theme,
            true,
            time,
            Some(&tx),
            &stats,
        );
        state
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
    };
    draw(&mut output, 0., [200, 10, 20]);
    let first = rx.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_eq!(first.time, 0.);
    assert_eq!(first.pixels.packed(82)[..4], [20, 10, 200, 255]);
    drop(first);
    let rendered_frames = output.ctx.cumulative_frame_nr();
    let sequence = output.sequence;
    let texture = output.id;
    // Deterministic overload with no outstanding real GPU work.
    output.pending.store(3, Ordering::Relaxed);
    draw(&mut output, 0.01, [20, 200, 10]);
    assert_eq!(output.ctx.cumulative_frame_nr(), rendered_frames);
    assert_eq!(output.sequence, sequence);
    assert_eq!(output.id, texture);
    assert!(rx.try_recv().is_err());
    assert_eq!(stats.gpu_busy.load(Ordering::Relaxed), 1);
    assert_eq!(stats.missed.load(Ordering::Relaxed), 1);
    output.pending.store(0, Ordering::Relaxed);
    draw(&mut output, 0.02, [10, 20, 200]);
    let resumed = rx.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_eq!(resumed.time, 0.02);
    assert_eq!(resumed.pixels.packed(82)[..4], [200, 20, 10, 255]);
    assert_eq!(output.sequence, sequence + 1);
    assert_eq!(output.pending.load(Ordering::Relaxed), 0);
    assert_eq!(stats.missed.load(Ordering::Relaxed), 1);
}

#[test]
#[ignore = "requires GPU; tests every effect, bypass and source reuse from pixel readback"]
fn master_and_layer_effects_change_pixels_and_bypass_cleanly() {
    use crate::layers::{EffectKind, Effects, Master};
    let state = block_on(egui_wgpu::RenderState::create(
        &Default::default(),
        &wgpu::Instance::default(),
        None,
        Default::default(),
    ))
    .unwrap();
    let errors = state.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let size = [256, 128];
    let mut output = Output::new(state.clone(), size, 120);
    let frame = crate::analysis::test_audio_frame(&[]);
    let theme = AppTheme::default();
    let stats = Arc::new(Stats::default());
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let mut pane = ModulePane::new(ModuleKind::Tunnel);
    let source: Vec<_> = (0..size[1])
        .flat_map(|y| {
            (0..size[0]).flat_map(move |x| {
                if x > 84 && x < 128 && y > 18 && y < 90 {
                    [240_u8, 220, 160, 255]
                } else {
                    [
                        (x * 255 / size[0]) as u8,
                        (y * 203 / size[1]) as u8,
                        ((x + 3 * y) % 222) as u8,
                        255,
                    ]
                }
            })
        })
        .collect();
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::write_buffer_with_format(
        &mut bytes,
        &source,
        size[0],
        size[1],
        image::ExtendedColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .unwrap();
    pane.layer_image =
        Some(crate::modules::ImageAsset::from_bytes("effect-test.png", bytes.get_ref()).unwrap());
    pane.layer = Some(Layer {
        blend: Blend::Normal,
        ..Default::default()
    });
    let mut draw = |output: &mut Output, master, fx, visible, opacity| {
        let layer = pane.layer.as_mut().unwrap();
        layer.fx = fx;
        layer.opacity = opacity;
        layer.visible = visible;
        output.draw_scene(
            &mut Scene {
                panes: std::slice::from_mut(&mut pane),
                master,
                single: None,
                layers: &[0],
                background: Background::default(),
            },
            &frame,
            &theme,
            true,
            0.,
            Some(&tx),
            &stats,
        );
        state
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        rx.recv_timeout(Duration::from_secs(3))
            .unwrap()
            .pixels
            .packed(size[0] as usize)
    };
    let baseline = draw(&mut output, Master::default(), Effects::default(), true, 1.);
    let stable_layer_id = output.planes[0].render.id;
    for effect in EffectKind::ALL {
        let mut fx = Effects::default();
        fx.add(effect);
        if effect == EffectKind::ColorGrade {
            fx.saturation = 0.45;
        }
        let target = draw(
            &mut output,
            Master {
                fx,
                ..Default::default()
            },
            Effects::default(),
            true,
            1.,
        );
        let difference = target
            .iter()
            .zip(&baseline)
            .filter(|(a, b)| a.abs_diff(**b) > 2)
            .count();
        assert!(
            difference > 1000,
            "{effect:?} must change pixels: {difference}"
        );
        let layer = draw(&mut output, Master::default(), fx, true, 1.);
        let layer_difference = target
            .iter()
            .zip(&layer)
            .filter(|(a, b)| a.abs_diff(**b) > 2)
            .count();
        assert!(
            layer_difference < 1000,
            "{effect:?} renders differently on opaque layer and Master: {layer_difference}"
        );
        fx.set_enabled(effect, false);
        assert_eq!(
            draw(
                &mut output,
                Master {
                    fx,
                    ..Default::default()
                },
                Effects::default(),
                true,
                1.
            ),
            baseline
        );
        fx.set_enabled(effect, true);
        fx.bypass = true;
        assert_eq!(draw(&mut output, Master::default(), fx, true, 1.), baseline);
    }
    let mut all = Effects::default();
    for effect in EffectKind::ALL {
        all.add(effect);
    }
    let rendered = draw(
        &mut output,
        Master {
            fx: all,
            ..Default::default()
        },
        all,
        true,
        1.,
    );
    assert_ne!(rendered, baseline);
    draw(&mut output, Master::default(), all, false, 1.);
    draw(&mut output, Master::default(), all, true, 0.);
    assert_eq!(output.planes[0].render.id, stable_layer_id);
    assert_eq!(
        draw(&mut output, Master::default(), Effects::default(), true, 1.),
        baseline
    );
    assert!(block_on(errors.pop()).is_none());
    assert_eq!(stats.missed.load(Ordering::Relaxed), 0);
}

#[test]
#[ignore = "requires GPU pixel readback"]
fn expanded_blends_respect_opacity_background_and_layer_order() {
    use crate::background::Mode;
    let state = block_on(egui_wgpu::RenderState::create(
        &Default::default(),
        &wgpu::Instance::default(),
        None,
        Default::default(),
    ))
    .unwrap();
    let errors = state.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut output = Output::new(state.clone(), [64, 64], 60);
    let stats = Arc::new(Stats::default());
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let frame = crate::analysis::test_audio_frame(&[]);
    let theme = AppTheme::default();
    let mut pane = ModulePane::new(ModuleKind::Tunnel);
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::write_buffer_with_format(
        &mut bytes,
        &[64, 128, 192, 255],
        1,
        1,
        image::ExtendedColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .unwrap();
    pane.layer_image =
        Some(crate::modules::ImageAsset::from_bytes("color.png", bytes.get_ref()).unwrap());
    pane.layer = Some(Layer::default());
    let mut panes = vec![pane];
    let base = [192, 64, 128];
    let mut draw = |mode, opacity, master_level| {
        let layer = panes[0].layer.as_mut().unwrap();
        layer.blend = mode;
        layer.opacity = opacity;
        let mut scene = Scene {
            master: crate::layers::Master {
                level: master_level,
                ..Default::default()
            },
            panes: &mut panes,
            single: None,
            layers: &[0],
            background: Background {
                mode: Mode::Color,
                start: base,
                ..Default::default()
            },
        };
        output.draw_scene(&mut scene, &frame, &theme, true, 0., Some(&tx), &stats);
        state
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let pixels = rx
            .recv_timeout(Duration::from_secs(3))
            .unwrap()
            .pixels
            .packed(64);
        let center = pixels.as_chunks::<4>().0[32 * 64 + 32];
        assert_eq!(center[3], 255);
        [center[2], center[1], center[0]]
    };
    for &mode in Blend::GROUPS.iter().flat_map(|group| group.iter()) {
        assert_eq!(draw(mode, 0., 1.), base, "zero opacity {mode:?}");
        let actual = draw(mode, 1., 1.);
        assert_eq!(
            serde_json::from_str::<Blend>(&serde_json::to_string(&mode).unwrap()).unwrap(),
            mode
        );
        if let Some(expected) = match mode {
            Blend::Normal => Some([64, 128, 192]),
            Blend::Darken => Some([64, 64, 128]),
            Blend::Lighten => Some([192, 128, 192]),
            Blend::Difference => Some([128, 64, 64]),
            Blend::Subtract => Some([128, 0, 0]),
            Blend::LinearBurn => Some([1, 0, 65]),
            Blend::Overlay => Some([161, 64, 192]),
            Blend::HardLight => Some([96, 65, 192]),
            _ => None,
        } {
            assert!(
                actual
                    .iter()
                    .zip(expected)
                    .all(|(actual, expected)| actual.abs_diff(expected) <= 2),
                "{mode:?} {actual:?} expected {expected:?}"
            );
        }
        if mode.advanced() {
            let partial = draw(mode, 0.5, 1.);
            let expected = std::array::from_fn::<_, 3, _>(|i| {
                ((u16::from(base[i]) + u16::from(actual[i])) / 2) as u8
            });
            assert!(
                partial
                    .iter()
                    .zip(expected)
                    .all(|(a, b)| a.abs_diff(b) <= 2),
                "{mode:?} {partial:?} expected {expected:?}"
            );
        }
    }
    assert_eq!(draw(Blend::Difference, 1., 0.5), [64, 32, 32]);
    drop(draw);
    let mut second = ModulePane::new(ModuleKind::Spectrum);
    second.layer_image = Some(crate::media::tests::image("bars.png"));
    second.layer = Some(Layer {
        blend: Blend::Difference,
        ..Default::default()
    });
    panes[0].layer = Some(Layer {
        blend: Blend::Overlay,
        ..Default::default()
    });
    panes.push(second);
    let render_order = |output: &mut Output, panes: &mut [ModulePane], order: &[usize]| {
        output.draw_scene(
            &mut Scene {
                master: Default::default(),
                panes,
                layers: order,
                single: None,
                background: Background {
                    mode: Mode::Color,
                    start: base,
                    ..Default::default()
                },
            },
            &frame,
            &theme,
            true,
            0.,
            Some(&tx),
            &stats,
        );
        state
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        rx.recv_timeout(Duration::from_secs(3))
            .unwrap()
            .pixels
            .packed(64)
    };
    let forward = render_order(&mut output, &mut panes, &[0, 1]);
    let backward = render_order(&mut output, &mut panes, &[1, 0]);
    assert_ne!(forward, backward);
    assert!(block_on(errors.pop()).is_none());
}

fn demo_panes() -> Vec<ModulePane> {
    let mut panes = [
        ModuleKind::Tunnel,
        ModuleKind::Hologram,
        ModuleKind::Hologram,
    ]
    .into_iter()
    .map(ModulePane::new)
    .collect::<Vec<_>>();
    let mut tunnel = panes[0].copy_settings();
    if let ModuleSettings::Tunnel(s) = &mut tunnel {
        s.tunnel_motion.axial = true;
        s.tunnel_motion.travel_seconds = 1.3;
    }
    assert!(panes[0].paste_settings(&tunnel));
    let mut section = panes[2].copy_settings();
    if let ModuleSettings::Hologram(s) = &mut section {
        s.sections.view = 1;
        s.zoom = 1.04;
    }
    assert!(panes[2].paste_settings(&section));
    panes[0].layer = Some(Layer::default());
    panes[1].layer = Some(Layer {
        blend: Blend::Screen,
        order: 1,
        ..Layer::default()
    });
    panes
}

/// Portable counterpart to the recording. Keep the demo editable and verify
/// that featured sources and the two performance looks work after reopening.
#[test]
#[ignore = "writes the editable performance example to the temporary directory"]
fn export_performance_project() {
    use crate::{
        project::{Project, SceneState},
        scenes::Book,
        workspace::{Axis, Tile},
    };
    let mut mix = demo_panes();
    let (pair, rest) = mix.split_at_mut(2);
    let slice = &mut rest[0];
    let state = |panes: &[&ModulePane], macros: crate::macros::scene::SceneMacros| SceneState {
        background: Background::default(),
        macros: Some(macros),
        signals: Default::default(),
        panes: panes.iter().map(|p| p.snapshot()).collect(),
        layout: Some(if panes.len() == 1 {
            Tile::Pane(0)
        } else {
            Tile::split(Axis::Horizontal, 0.5, Tile::Pane(0), Tile::Pane(1))
        }),
        selected_pane: 0,
        analysis: AnalysisSettings {
            fft_size: 4096,
            analysis_fps: 120,
            ..Default::default()
        },
    };
    let tunnel = &mut pair[0];
    tunnel.featured = true;
    let layer = tunnel.layer.take();
    let mut scenes = Book::new(state(&[tunnel], Default::default()));
    scenes.rename(1, "Approach");
    scenes.current_mut().unwrap().note =
        "Each ring carries the spectrum from the far end toward the camera.".into();
    tunnel.layer = layer;
    tunnel.layer.as_mut().unwrap().opacity = 0.65;
    pair[1].layer.as_mut().unwrap().scale = 0.55;
    let mix = pair;
    let mut macros = crate::macros::scene::SceneMacros {
        open: true,
        ..Default::default()
    };
    macros.master = performance_grade();
    macros.master.fx.bloom = 0.10;
    macros.capture_mix(0, mix);
    mix[1].layer.as_mut().unwrap().scale = 1.1;
    macros.master.fx.bloom = 0.42;
    macros.capture_mix(1, mix);
    macros.morph_mix(0.56, mix);
    let id = scenes
        .insert(
            "Parallax".into(),
            state(&[&mix[0], &mix[1]], macros.clone()),
        )
        .unwrap();
    scenes.current_mut().unwrap().note =
        "Open Layers for the combined view. Sweep A to B in Scenes → Performance looks to bring the knot forward."
            .into();
    slice.featured = true;
    scenes
        .insert("Equator".into(), state(&[slice], Default::default()))
        .unwrap();
    scenes.current_mut().unwrap().note =
        "A cross section through the knot. Change Slice position in Geometry.".into();
    macros.capture_mix(0, mix);
    for pane in mix.iter_mut() {
        pane.layer.as_mut().unwrap().opacity = 0.;
    }
    macros.capture_mix(1, mix);
    macros.recall_mix(0, mix);
    scenes
        .insert("Afterimage".into(), state(&[&mix[0], &mix[1]], macros))
        .unwrap();
    scenes.current_mut().unwrap().note =
        "Move A to B to fade both layers to black. Return to A to bring them back.".into();
    scenes.switch(id).unwrap();
    let project = Project {
        format: "symphos-project".to_owned(),
        version: 2,
        scenes,
    };
    let path = std::env::temp_dir().join(format!("parallax-{}.symphos.json", std::process::id()));
    project.save(&path).unwrap();
    let reopened = Project::open(&path).unwrap();
    assert_eq!(reopened.scenes.scenes.len(), 4);
    assert!(reopened.scenes.scenes[0].state.panes[0].featured);
    for index in [1, 3] {
        let scene = &reopened.scenes.scenes[index].state;
        let mut saved_mix = scene.macros.clone().unwrap();
        assert_eq!(saved_mix.snapshots.matched(), 3);
        for (pane, saved) in mix.iter_mut().zip(&scene.panes) {
            pane.restore(saved);
        }
        saved_mix.morph_mix(1., mix);
        if index == 1 {
            assert_eq!(saved_mix.master.fx.bloom, 0.42);
            assert_eq!(mix[1].layer.unwrap().scale, 1.1);
        } else {
            assert!(mix.iter().all(|p| p.layer.unwrap().opacity == 0.));
        }
    }
    eprintln!("{}", path.display());
}

/// Measure the complete Master path without encoding or CPU readback. Waiting
/// after each measured frame includes GPU execution and exposes frame-budget
/// misses independently of the desktop's refresh rate.
#[test]
#[ignore = "requires Metal; reports Master preview CPU and GPU frame times"]
fn benchmark_master_preview() {
    let state = block_on(egui_wgpu::RenderState::create(
        &Default::default(),
        &wgpu::Instance::default(),
        None,
        Default::default(),
    ))
    .unwrap();
    let scope = state.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let theme = AppTheme::default();
    let mut frame = crate::analysis::test_audio_frame(&[(80., 0.22), (330., 0.15), (4400., 0.04)]);
    for (label, kinds) in [
        ("Two layers", vec![ModuleKind::Tunnel, ModuleKind::Hologram]),
        (
            "Four layers",
            vec![
                ModuleKind::Waterfall,
                ModuleKind::Filament,
                ModuleKind::Cymatics,
                ModuleKind::Spectrum,
            ],
        ),
    ] {
        for size in [[960, 540], [1920, 1080], [2560, 1440]] {
            for bloom in [false, true] {
                let mut panes: Vec<_> = kinds.iter().copied().map(ModulePane::new).collect();
                let layers: Vec<_> = (0..panes.len()).collect();
                for (i, pane) in panes.iter_mut().enumerate() {
                    pane.layer = Some(Layer {
                        order: i,
                        opacity: 0.85,
                        ..Default::default()
                    });
                }
                let mut output = Output::new(state.clone(), size, 120);
                let mut master = crate::layers::Master::default();
                if bloom {
                    master.fx.bloom = 0.38;
                }
                let mut cpu_times = Vec::new();
                let mut frame_times = Vec::new();
                for tick in 0..90 {
                    frame.sequence += 1;
                    for pane in &mut panes {
                        pane.ingest_input(&[], &frame);
                    }
                    let start = Instant::now();
                    output.draw_preview(
                        &mut Scene {
                            master,
                            panes: &mut panes,
                            single: None,
                            layers: &layers,
                            background: Background::default(),
                        },
                        &frame,
                        &theme,
                        true,
                        tick as f64 / 120.,
                    );
                    let cpu = start.elapsed();
                    state
                        .device
                        .poll(wgpu::PollType::wait_indefinitely())
                        .unwrap();
                    if tick >= 20 {
                        cpu_times.push(cpu.as_secs_f64() * 1000.);
                        frame_times.push(start.elapsed().as_secs_f64() * 1000.);
                    }
                }
                cpu_times.sort_by(f64::total_cmp);
                frame_times.sort_by(f64::total_cmp);
                eprintln!(
                    "{label}, {}x{}, bloom={bloom}: CPU median {:.2} ms, frame median {:.2} ms, p95 {:.2} ms",
                    size[0], size[1], cpu_times[35], frame_times[35], frame_times[66]
                );
            }
        }
    }
    assert!(block_on(scope.pop()).is_none());
}
