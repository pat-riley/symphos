//! Opt-in, isolated native development soak. Exercises the normal application,
//! audio engine, scene switches, audience viewport and movie encoder.
use super::*;
use crate::{
    colors::Palette,
    layers::{Blend, EffectKind, Layer},
    recording::{Codec, Encoding, Quality},
    signals::{Bank, Input, guided::Kind},
};
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{BufWriter, Write},
    path::PathBuf,
};

struct Phase {
    scene: u64,
    size: [u32; 2],
    fps: u32,
    dock: Dock,
}
#[derive(Clone, Copy)]
enum Dock {
    Signals,
    Macros,
    Mixer,
    Closed,
    Export,
}

struct Clip {
    minute: u64,
    duration: u64,
    name: &'static str,
    size: [u32; 2],
    fps: u32,
    encoding: Encoding,
    full_resolution: bool,
}
const CLIPS: [Clip; 5] = [
    Clip {
        minute: 2,
        duration: 75,
        name: "1080p120-h264",
        size: [1920, 1080],
        fps: 120,
        encoding: Encoding {
            codec: Codec::H264,
            quality: Quality::Maximum,
        },
        full_resolution: false,
    },
    Clip {
        minute: 14,
        duration: 45,
        name: "4k60-hevc",
        size: [3840, 2160],
        fps: 60,
        encoding: Encoding {
            codec: Codec::Hevc,
            quality: Quality::High,
        },
        full_resolution: true,
    },
    Clip {
        minute: 17,
        duration: 45,
        name: "4k60-hevc-balanced",
        size: [3840, 2160],
        fps: 60,
        encoding: Encoding {
            codec: Codec::Hevc,
            quality: Quality::High,
        },
        full_resolution: false,
    },
    Clip {
        minute: 23,
        duration: 60,
        name: "portrait60-h264",
        size: [1080, 1920],
        fps: 60,
        encoding: Encoding {
            codec: Codec::H264,
            quality: Quality::High,
        },
        full_resolution: false,
    },
    Clip {
        minute: 35,
        duration: 480,
        name: "long-1080p120-hevc",
        size: [1920, 1080],
        fps: 120,
        encoding: Encoding {
            codec: Codec::Hevc,
            quality: Quality::High,
        },
        full_resolution: false,
    },
];

pub(super) struct Reliability {
    dir: PathBuf,
    events: BufWriter<File>,
    start: Instant,
    duration: Duration,
    phase: Option<u64>,
    next_clip: usize,
    clip: Option<(usize, Option<Instant>)>,
    last_sample: Option<Instant>,
    finished: bool,
}
impl Reliability {
    pub(super) fn requested() -> bool {
        std::env::args().any(|arg| arg.starts_with("--reliability-seconds="))
    }

    pub(super) fn start(app: &mut SymphosApp) -> Option<Self> {
        if !Self::requested() {
            return None;
        }
        match Self::initialize(app) {
            Ok(run) => Some(run),
            Err(error) => {
                crate::issues::record("Reliability run", &error);
                eprintln!("Reliability run failed to initialize: {error}");
                std::process::exit(2);
            }
        }
    }
    fn initialize(app: &mut SymphosApp) -> Result<Self, String> {
        let seconds = std::env::args()
            .find_map(|arg| {
                arg.strip_prefix("--reliability-seconds=")
                    .and_then(|s| s.parse::<u64>().ok())
            })
            .filter(|s| (60..=86_400).contains(s))
            .ok_or("Choose 60–86400 seconds for the reliability run.")?;
        let options = crate::development::options()
            .filter(|options| options.demo)
            .ok_or("Requires --dev --demo-audio.")?;
        let dir = std::env::var_os("SYMPHOS_DEV_DIR")
            .map(PathBuf::from)
            .filter(|dir| dir == &options.dir && dir.is_absolute())
            .ok_or("Requires an absolute isolated SYMPHOS_DEV_DIR.")?;
        // Refuse to change any established workspace or repeat a previous run.
        if dir.join("workspace.json").exists() || !dir.join("reliability-isolated").is_file() {
            return Err("A fresh marked diagnostic directory is required.".into());
        }
        let events = File::options()
            .create_new(true)
            .write(true)
            .open(dir.join("events.jsonl"))
            .map_err(|e| e.to_string())?;
        let mut states = Vec::new();
        for (kinds, name) in [
            (
                [
                    ModuleKind::Waterfall,
                    ModuleKind::Sphere,
                    ModuleKind::Filament,
                    ModuleKind::Spectrum,
                ]
                .as_slice(),
                "Spectral layers",
            ),
            (
                [ModuleKind::Hologram, ModuleKind::Tunnel].as_slice(),
                "Interference",
            ),
            (
                [
                    ModuleKind::Orbital,
                    ModuleKind::Cymatics,
                    ModuleKind::SpectralBloom,
                    ModuleKind::ParticleWaves,
                ]
                .as_slice(),
                "Particle studies",
            ),
        ] {
            let state = scene(app, kinds);
            if !state.validate() {
                return Err(format!("Invalid diagnostic scene: {name}"));
            }
            states.push((name, state));
        }
        let mut book = crate::scenes::Book::new(states[0].1.clone());
        book.current_mut().unwrap().name = states[0].0.into();
        for (name, state) in states.iter().skip(1) {
            book.insert((*name).into(), state.clone())
                .ok_or("Could not create diagnostic scene.")?;
        }
        let first = book.switch(1).ok_or("Missing diagnostic scene.")?;
        app.scenes = book;
        app.apply_scene(first);
        app.appearance.keep_awake = true;
        app.appearance.show_panel_gaps = false;
        app.manager.library_open = false;
        app.sidebar_open = false;
        app.studio.master_pane = Some(Edge::Right);
        app.studio.master_fraction = 0.45;
        app.render_fps = 120;
        app.output.apply_preferences(crate::output::Preferences {
            resolution: Some([1920, 1080]),
            fps: Some(120),
            fade_seconds: 0.3,
            full_resolution_shaders: false,
        });
        app.output.toggle(&app.panes[0]);
        app.performance.start_capture(dir.join("performance.csv"));
        let mut run = Self {
            dir,
            events: BufWriter::new(events),
            start: Instant::now(),
            duration: Duration::from_secs(seconds),
            phase: None,
            next_clip: 0,
            clip: None,
            last_sample: None,
            finished: false,
        };
        run.event("started", json!({"duration_seconds": seconds, "issues": crate::issues::count(), "app": env!("CARGO_PKG_VERSION"), "scenes": app.scenes.scenes.len()}));
        Ok(run)
    }
    fn event(&mut self, kind: &str, value: Value) {
        let entry =
            json!({"elapsed": self.start.elapsed().as_secs_f64(), "event": kind, "detail":value});
        if writeln!(self.events, "{entry}")
            .and_then(|_| self.events.flush())
            .is_err()
        {
            eprintln!("Could not write diagnostic events");
        }
    }
    fn phase_at(&self, elapsed: Duration) -> (u64, Phase) {
        // Repeat comparable workloads at the beginning and end. The middle
        // alternates demanding geometry, volumetric shaders, and particle mixes.
        let minute = elapsed.as_secs() / 60;
        let stage = if !(10..50).contains(&minute) {
            0
        } else if minute < 20 {
            1
        } else if minute < 30 {
            2
        } else {
            3
        };
        let tick = minute / 2;
        let phase = match stage {
            0 => Phase {
                scene: 1,
                size: [1920, 1080],
                fps: 120,
                dock: if tick.is_multiple_of(2) {
                    Dock::Signals
                } else {
                    Dock::Macros
                },
            },
            1 => Phase {
                scene: 2,
                size: [3840, 2160],
                fps: 60,
                dock: if tick.is_multiple_of(2) {
                    Dock::Mixer
                } else {
                    Dock::Closed
                },
            },
            2 => Phase {
                scene: 3,
                size: [1920, 1080],
                fps: 60,
                dock: if tick.is_multiple_of(2) {
                    Dock::Signals
                } else {
                    Dock::Mixer
                },
            },
            _ => Phase {
                scene: 1 + tick % 3,
                size: [1920, 1080],
                fps: 120,
                dock: if tick.is_multiple_of(2) {
                    Dock::Macros
                } else {
                    Dock::Export
                },
            },
        };
        (stage * 100 + tick, phase)
    }
    pub(super) fn tick(&mut self, app: &mut SymphosApp, ctx: &egui::Context) {
        if self.finished {
            return;
        }
        let elapsed = self.start.elapsed();
        if elapsed >= self.duration {
            app.recording.stop();
            if !app.recording.busy() {
                self.event("finished", json!({"issues":crate::issues::count(),"recording":app.recording.capture_status(),"storage_notice":app.storage.notice}));
                app.performance.stop_capture();
                let project = crate::project::Project::capture(app.workspace(ctx));
                let path = self.dir.join("final.symphos");
                let result = project.save(&path).and_then(|_| {
                    let reopened = crate::project::Project::open(&path)?;
                    if reopened.scenes == project.scenes {
                        Ok(())
                    } else {
                        Err("Saved scenes or macro mappings changed on reopen.".into())
                    }
                });
                self.event(
                    "project_roundtrip",
                    json!({"ok": result.is_ok(), "error": result.err()}),
                );
                let _ = std::fs::write(self.dir.join("issues.log"), crate::issues::report());
                self.finished = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }
        let schedule_scale = (3600. / self.duration.as_secs_f64()).max(1.);
        let scheduled = elapsed.mul_f64(schedule_scale);
        let (id, phase) = self.phase_at(scheduled);
        if self.phase != Some(id) {
            if app.scenes.active_scene != phase.scene {
                app.scene_action(crate::scenes::Action::Switch(phase.scene));
                app.studio.master_pane = Some(Edge::Right);
            }
            app.render_fps = phase.fps;
            app.output.apply_preferences(crate::output::Preferences {
                resolution: Some(phase.size),
                fps: Some(phase.fps),
                fade_seconds: 0.3,
                full_resolution_shaders: false,
            });
            app.output.follow = true;
            if !app.output.is_open() {
                app.output.toggle(&app.panes[0]);
            }
            app.signal_ui.lock().unwrap().show_signals = matches!(phase.dock, Dock::Signals);
            app.scene_macros.open = matches!(phase.dock, Dock::Macros);
            app.studio.session.open = matches!(phase.dock, Dock::Mixer);
            app.studio.session.scenes = false;
            app.studio.session.mixer_previews = true;
            app.sidebar_open = matches!(phase.dock, Dock::Export);
            app.studio.output_panel = app.sidebar_open.then_some(OutputPanel::Export);
            app.dock_height = if id.is_multiple_of(2) { 220. } else { 350. };
            let editor_size = match id / 100 {
                1 => [960., 680.],
                2 => [1180., 760.],
                _ => [1440., 940.],
            };
            if self.phase.is_none_or(|previous| previous / 100 != id / 100) {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                    editor_size[0],
                    editor_size[1],
                )));
            }
            // Exercise presentation while the editor is minimized, followed by
            // restoration. Leave the independent audience viewport running.
            if id == 323 || self.phase == Some(323) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(id == 323));
            }
            // Test installing and bypassing the newer effects on the running
            // program, as well as preserving them through scene transitions.
            if id / 100 == 3 {
                let effect = [
                    EffectKind::Kaleidoscope,
                    EffectKind::HueShift,
                    EffectKind::Posterize,
                    EffectKind::Grain,
                ][id as usize % 4];
                let rack = &mut app.scene_macros.master.fx;
                if rack.contains(effect) {
                    rack.set_enabled(effect, !rack.enabled(effect));
                } else {
                    rack.add(effect);
                }
            }
            self.event(
                "phase",
                json!({"scene":phase.scene, "resolution":phase.size, "fps":phase.fps,"stage":id, "editor_size":editor_size}),
            );
            self.phase = Some(id);
        }
        if let Some((index, armed)) = &mut self.clip {
            let status = app.recording.capture_status();
            if !app.recording.busy() {
                let index = *index;
                self.clip = None;
                self.event(
                    "clip_complete",
                    json!({"name":CLIPS[index].name,"status":status}),
                );
            } else if status["armed"].as_bool() == Some(true) {
                let start = armed.get_or_insert_with(Instant::now);
                if start.elapsed()
                    >= Duration::from_secs_f64(
                        (CLIPS[*index].duration as f64 / schedule_scale).max(5.),
                    )
                    && app.recording.active()
                {
                    app.recording.stop();
                }
            }
        } else if let Some(clip) = CLIPS.get(self.next_clip)
            && scheduled.as_secs() >= clip.minute * 60
            && elapsed.as_secs_f64() + (clip.duration as f64 / schedule_scale).max(5.) + 5.
                < self.duration.as_secs_f64()
        {
            let index = self.next_clip;
            self.next_clip += 1;
            let file = self.dir.join(format!("{}.mp4", clip.name));
            let result = app.recording.test_capture(
                file,
                clip.size,
                clip.fps,
                clip.encoding,
                clip.full_resolution,
                48_000,
            );
            self.event("clip_start", json!({"name":clip.name,"size":clip.size,"fps":clip.fps,"ok":result.is_ok(),"error":result.as_ref().err()}));
            if result.is_ok() {
                self.clip = Some((index, None));
            }
        }
        if elapsed >= Duration::from_secs(2)
            && self
                .last_sample
                .is_none_or(|last| last.elapsed() >= Duration::from_secs(30))
        {
            self.last_sample = Some(Instant::now());
            let audio = app.engine.analysis().snapshot.load_full();
            let signals = app.signal_ui.lock().unwrap().snapshot.clone();
            let master = app.output.metrics();
            self.event("sample", json!({"audio_sequence":audio.sequence,"dropped_samples":audio.dropped_samples,"rms":audio.rms,"signals":signals.values.iter().map(|(id, sample)| (id, sample.value)).collect::<Vec<_>>(),"issues":crate::issues::count(),"master":master,"recording":app.recording.capture_status(),"scene":app.scenes.active_scene,"storage_notice":app.storage.notice}));
        }
    }
}

fn scene(app: &SymphosApp, kinds: &[ModuleKind]) -> crate::project::SceneState {
    let mut signals = Bank::default();
    let lfo = signals.add_source(Input::Lfo).unwrap();
    let mut bass_route = 0;
    for kind in [
        Kind::Bass,
        Kind::Attacks,
        Kind::Mid,
        Kind::High,
        Kind::Loudness,
        Kind::Beat,
    ] {
        let id = signals.add_source(Input::System).unwrap();
        assert!(
            signals
                .channels
                .iter_mut()
                .find(|d| d.id == id)
                .unwrap()
                .set_signal_kind(kind)
        );
        if kind == Kind::Bass {
            bass_route = id;
            let channel = signals.channels.iter_mut().find(|d| d.id == id).unwrap();
            channel
                .inserts
                .as_mut()
                .unwrap()
                .add(
                    Input::System,
                    0,
                    crate::signals::inserts::Effect::Filter {
                        low: 25.,
                        high: 280.,
                    },
                )
                .unwrap();
        }
    }
    signals.sync_slots();
    let mut macros = crate::macros::scene::SceneMacros::default();
    let mut panes = Vec::new();
    for (i, kind) in kinds.iter().enumerate() {
        let mut pane = ModulePane::new_with_palette(*kind, Palette::Theme);
        if i == 1 && bass_route != 0 {
            pane.audio_input = crate::signals::audio::Connection::Input(bass_route);
        }
        pane.layer = Some(Layer {
            order: i,
            visible: true,
            opacity: if i == 0 { 1. } else { 0.6 },
            blend: [Blend::Normal, Blend::Screen, Blend::Add, Blend::SoftLight][i],
            ..Default::default()
        });
        let (field, label, limit) = match kind {
            ModuleKind::Waterfall => ("height", "Relief", 3.),
            ModuleKind::Filament => ("spectrum_reach", "Reach", 2.5),
            ModuleKind::Hologram | ModuleKind::Tunnel => ("brightness", "Light", 4.),
            ModuleKind::Orbital => ("orb_audio_size", "Pulse", 2.),
            _ => ("brightness", "Light", 2.),
        };
        if let Some(default) = crate::macros::get(&pane.copy_settings(), field) {
            macros.slots[i] = crate::macros::Slot {
                parameter: Some(crate::macros::ParameterSpec {
                    field: field.into(),
                    label: label.into(),
                    min: 0.,
                    max: limit,
                    safe_min: 0.,
                    safe_max: limit,
                    default,
                    integer: false,
                    logarithmic: false,
                    scale: 1.,
                }),
                target: Some(pane.target_context()),
                signal: Some(if i % 2 == 0 { lfo } else { bass_route }),
                depth: 0.08,
                ..Default::default()
            };
        }
        panes.push(pane.snapshot());
    }
    for effect in [
        EffectKind::Bloom,
        EffectKind::Vignette,
        EffectKind::Chromatic,
    ] {
        macros.master.fx.add(effect);
    }
    macros.master.fx.chromatic = 0.10;
    macros.master.fx.bloom = 0.3;
    if kinds[0] == ModuleKind::Hologram {
        macros.master.fx.add(EffectKind::Blur);
        macros.master.fx.blur = 0.18;
    }
    let mut analysis = app.capture_scene().analysis;
    analysis.analysis_fps = 120;
    crate::project::SceneState {
        background: Default::default(),
        macros: Some(macros),
        signals,
        panes,
        selected_pane: 0,
        analysis,
        layout: Some(if kinds.len() == 4 {
            Tile::default_view()
        } else {
            Tile::split(Axis::Horizontal, 0.5, Tile::Pane(0), Tile::Pane(1))
        }),
    }
}
