use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Color32, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, Vec2,
};

use crate::analysis::AnalysisFrame;
use crate::audio::{AudioEngine, AudioEvent, AudioSource, AudioStatus, SourceKind};
use crate::global_bar::{BarInfo, GlobalBar};
use crate::help::{self, HoverHelp};
use crate::icons::{self, Icon};
use crate::modules::{ModuleKind, ModulePane, ModuleSettings};
use crate::theme::{AppTheme, AppearancePreferences};

mod clip_inspector;
mod history;
mod input_routing;
mod library;
mod master_pane;
mod menu;
mod mixer;
mod output_properties;
use output_properties::OutputPanel;
mod pane_menu;
mod presentation;
mod project_browser;
#[cfg(all(feature = "development", target_os = "macos"))]
mod reliability;
mod remote;
mod scene_clips;
mod scene_library;
mod settings;
mod studio;
mod transport;
mod visualizer_inspector;
use crate::workspace::{self, Axis, Edge, MAX_PANES, PresetContent, Session, Storage, Tile};
use crate::workspace_ui::{self, DragPayload, Manager, Scope};

const THEME_REFRESH_INTERVAL: Duration = Duration::from_millis(100);
const DEFAULT_SETTINGS_WIDTH: f32 = 236.0;
const DRAWER_ANIMATION_SECONDS: f32 = 0.22;

struct ProjectSave {
    path: std::path::PathBuf,
    worker: std::thread::JoinHandle<Result<(crate::project::Project, Vec<u8>), String>>,
}

pub struct SymphosApp {
    background: crate::background::Background,
    history: history::History,
    performance: crate::performance::Monitor,
    power: crate::power::KeepAwake,
    frame_pacer: crate::performance::Pacer,
    recording: crate::recording::Recorder,
    output: crate::output::Window,
    studio: studio::Studio,
    #[cfg(all(feature = "development", target_os = "macos"))]
    reliability: Option<reliability::Reliability>,
    #[cfg(feature = "development")]
    design_system: crate::development::gallery::Gallery,
    midi_runtime: Option<crate::midi::Runtime>,
    controller: crate::controller::Controller,
    midi_controller: crate::midi::mapping::Controller,
    signal_runtime: Option<crate::signals::Runtime>,
    signal_ui: crate::signals::ui::Shared,
    project_dialog: crate::project::Dialog,
    project_browser: project_browser::Browser,
    recovered_workspace: bool,
    scenes: crate::scenes::Book,
    saved_project: Option<Vec<u8>>,
    saving: Option<ProjectSave>,
    scene_browser: crate::scenes::Browser,
    media_browser: crate::media::Browser,
    scene_library: crate::scenes::library::Library,
    pending_scene: Option<crate::scenes::Action>,
    engine: AudioEngine,
    #[cfg(feature = "development")]
    development: Option<crate::development::Development>,
    sources: Vec<AudioSource>,
    selected_node: Option<String>,
    source_manually_selected: bool,
    status: AudioStatus,
    theme: AppTheme,
    automatic_theme: AppTheme,
    automatic_scale: f32,
    appearance: AppearancePreferences,
    pending_zoom: Option<f32>,
    settings_window: settings::SettingsWindow,
    last_theme_check: Instant,
    fullscreen: bool,
    panel_fullscreen: Option<usize>,
    fullscreen_macros: bool,
    show_inspector: bool,
    show_issues: bool,
    show_shortcuts: bool,
    settings_clipboard: Option<ModuleSettings>,
    pane_clipboard: Option<pane_menu::Clipboard>,
    display_fps: f32,
    render_fps: u32,
    last_frame: Instant,
    panes: Vec<ModulePane>,
    scene_macros: crate::macros::scene::SceneMacros,
    tiles: Option<Tile>,
    storage: Storage,
    manager: Manager,
    context: Option<egui::Context>,
    pending_close: Option<usize>,
    selected_pane: usize,
    // Visible selection is transient; shortcuts keep the last active pane.
    pane_highlighted: bool,
    sidebar_open: bool,
    sidebar_width: f32,
    library_width: f32,
    dock_height: f32,
    inspecting_signal: bool,
    inspecting_macro: Option<usize>,
    help_open: bool,
    global_bar: GlobalBar,
}

impl SymphosApp {
    pub fn new(context: &eframe::CreationContext<'_>) -> Self {
        crate::visuals::install(context);
        let theme = AppTheme::load_omarchy();
        apply_style(&context.egui_ctx, &theme);
        let engine = AudioEngine::start();
        engine.refresh_sources();
        let dir = workspace::directory();
        let session = Session::load(&dir);
        let recovered_workspace = session.is_some();
        let project_browser = project_browser::Browser::load(&dir, recovered_workspace);
        let midi_runtime = crate::midi::Runtime::start();
        let signal_runtime = Some(crate::signals::Runtime::start(
            engine.analysis().snapshot.clone(),
            midi_runtime.signals.clone(),
        ));
        let mut app = Self {
            midi_runtime: Some(midi_runtime),
            signal_runtime,
            controller: Default::default(),
            midi_controller: Default::default(),
            signal_ui: Default::default(),
            scene_macros: Default::default(),
            project_dialog: Default::default(),
            project_browser,
            recovered_workspace,
            scenes: Default::default(),
            saved_project: None,
            saving: None,
            background: Default::default(),
            history: Default::default(),
            performance: Default::default(),
            power: Default::default(),
            frame_pacer: Default::default(),
            recording: crate::recording::Recorder::new(context.wgpu_render_state.clone()),
            output: crate::output::Window::new(context.wgpu_render_state.clone()),
            #[cfg(feature = "development")]
            design_system: Default::default(),
            scene_browser: Default::default(),
            media_browser: Default::default(),
            scene_library: Default::default(),
            pending_scene: None,
            engine,
            #[cfg(feature = "development")]
            development: crate::development::Development::new(),
            sources: Vec::new(),
            selected_node: None,
            source_manually_selected: false,
            status: AudioStatus::Idle,
            automatic_theme: theme.clone(),
            automatic_scale: 1.0,
            appearance: AppearancePreferences::default(),
            pending_zoom: None,
            settings_window: settings::SettingsWindow::default(),
            theme,
            last_theme_check: Instant::now(),
            fullscreen: false,
            panel_fullscreen: None,
            fullscreen_macros: false,
            show_inspector: false,
            show_issues: false,
            show_shortcuts: false,
            settings_clipboard: None,
            pane_clipboard: None,
            display_fps: 0.0,
            render_fps: 60,
            last_frame: Instant::now(),
            panes: vec![
                ModulePane::new_with_palette(
                    crate::visualizer_catalog::season::initial_kind(),
                    AppearancePreferences::default().default_palette,
                ),
                ModulePane::new_with_palette(
                    ModuleKind::Spectrum,
                    AppearancePreferences::default().default_palette,
                ),
                ModulePane::new_with_palette(
                    ModuleKind::Waveform,
                    AppearancePreferences::default().default_palette,
                ),
                ModulePane::new_with_palette(
                    ModuleKind::Spectrogram,
                    AppearancePreferences::default().default_palette,
                ),
            ],
            selected_pane: 0,
            pane_highlighted: true,
            sidebar_open: true,
            sidebar_width: DEFAULT_SETTINGS_WIDTH,
            library_width: workspace_ui::LIBRARY_WIDTH,
            dock_height: workspace::default_macros_height(),
            inspecting_signal: false,
            inspecting_macro: None,
            help_open: false,
            studio: Default::default(),
            #[cfg(all(feature = "development", target_os = "macos"))]
            reliability: None,
            global_bar: GlobalBar::default(),
            tiles: Some(Tile::default_view()),
            storage: Storage::new(dir),
            manager: Manager::default(),
            context: None,
            pending_close: None,
        };
        if let Some(state) = session {
            app.output.apply_preferences(state.output);
            app.background = state.background;
            app.scene_macros = state.macros.clone().unwrap_or_else(|| {
                crate::macros::scene::SceneMacros::from_legacy(&state.panes, state.selected_pane)
            });
            app.scenes = state.scenes.clone().unwrap_or_default();
            app.project_dialog.current_path = state
                .project_path
                .as_ref()
                .map(|path| path.canonicalize().unwrap_or_else(|_| path.clone()));
            if let Some(path) = &state.project_path {
                app.project_dialog.path = path.display().to_string();
                if let Ok(project) = crate::project::Project::open(path) {
                    app.saved_project = serde_json::to_vec(&project).ok();
                    app.project_browser.remember_restored(
                        &app.storage.dir,
                        app.project_dialog.current_path.as_deref().unwrap_or(path),
                        &project,
                    );
                }
            }
            app.signal_ui
                .lock()
                .unwrap()
                .replace_bank(state.signals.clone());
            app.panes = state
                .panes
                .iter()
                .map(|state| {
                    let mut pane = ModulePane::new(state.kind);
                    pane.restore(state);
                    pane
                })
                .collect();
            app.tiles = state.layout;
            app.selected_pane = state.selected_pane;
            app.sidebar_open = state.sidebar_open;
            app.sidebar_width = state.sidebar_width;
            app.library_width = if state.library_width == 236. {
                workspace_ui::LIBRARY_WIDTH
            } else {
                state.library_width
            };
            // Older sessions can have independently resized Signals and Macros.
            let saved_dock_height = if state.macros_height == workspace::default_macros_height()
                && state.signals_height != workspace::default_signals_height()
            {
                state.signals_height
            } else {
                state.macros_height
            };
            app.dock_height = saved_dock_height.max(MIN_PERFORMANCE_DOCK_HEIGHT);
            app.help_open = state.help_open;
            app.storage.active = state.active_preset;
            *app.engine
                .analysis()
                .settings
                .lock()
                .unwrap_or_else(|error| error.into_inner()) = state.analysis;
            app.render_fps = state.render_fps;
            app.appearance = state.appearance;
            app.global_bar.stereo = state.meter_stereo;
            app.global_bar.channel = state.meter_channel;
        }
        app.scene_macros.localize(&app.panes, &app.open_panes());
        app.scenes.store(app.capture_scene());
        if app.scenes.active_clip_only {
            app.show_clip();
        }
        if !app.recovered_workspace
            || (app.project_browser.first_launch && app.project_dialog.current_path.is_none())
        {
            app.saved_project = serde_json::to_vec(&crate::project::Project::capture(
                app.workspace(&context.egui_ctx),
            ))
            .ok();
        }
        app.apply_appearance(&context.egui_ctx);
        #[cfg(all(feature = "development", target_os = "macos"))]
        {
            app.reliability = reliability::Reliability::start(&mut app);
            if app.reliability.is_some() {
                app.project_browser.finish(&app.storage.dir);
            }
        }
        app
    }

    fn workspace(&self, ctx: &egui::Context) -> Session {
        let zoom = ctx.zoom_factor();
        let (size, position) = ctx.input(|input| {
            let viewport = input.viewport();
            (
                viewport.inner_rect.and_then(|rect| {
                    let size = [rect.width() * zoom, rect.height() * zoom];
                    size.iter().all(|v| v.is_finite() && *v > 0.0).then(|| {
                        std::array::from_fn(|i| {
                            size[i]
                                .round()
                                .clamp(crate::workspace::MIN_WINDOW_SIZE[i], 8192.)
                        })
                    })
                }),
                viewport
                    .outer_rect
                    .map(|rect| [(rect.left() * zoom).round(), (rect.top() * zoom).round()]),
            )
        });
        let mut state = Session {
            background: self.background,
            macros: Some(self.scene_macros.clone()),
            project_path: self.project_dialog.current_path.clone(),
            scenes: None,
            signals: self
                .signal_ui
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .bank
                .clone(),
            version: 2,
            appearance: self.appearance.clone(),
            render_fps: self.render_fps,
            output: self.output.preferences(),
            demo: {
                #[cfg(feature = "development")]
                {
                    self.development.as_ref().is_some_and(|dev| dev.demo)
                }
                #[cfg(not(feature = "development"))]
                {
                    false
                }
            },
            panes: self.panes.iter().map(ModulePane::snapshot).collect(),
            layout: self.tiles.clone(),
            active_preset: self.storage.active.clone(),
            selected_pane: self.selected_pane,
            focused_pane: None,
            sidebar_open: self.sidebar_open,
            sidebar_width: self.sidebar_width,
            library_width: self.library_width,
            signals_height: self.dock_height,
            macros_height: self.dock_height,
            help_open: self.help_open,
            analysis: self
                .engine
                .analysis()
                .settings
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .clone(),
            meter_stereo: self.global_bar.stereo,
            meter_channel: self.global_bar.channel,
            window_size: size,
            window_position: position,
        };
        let mut scenes = self.scenes.clone();
        if let Some(grid) = scenes.launcher.as_mut() {
            grid.sync_playing(&self.panes, &self.scene_macros, |_| {});
        }
        scenes.store(crate::project::SceneState::capture(state.clone()));
        scenes.active_clip_only = self.studio.solo_clip.is_some();
        state.scenes = Some(scenes);
        state
    }

    fn capture_scene(&self) -> crate::project::SceneState {
        crate::project::SceneState {
            background: self.background,
            macros: Some(self.scene_macros.clone()),
            signals: self
                .signal_ui
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .bank
                .clone(),
            panes: self.panes.iter().map(ModulePane::snapshot).collect(),
            layout: self.tiles.clone(),
            selected_pane: self.selected_pane,
            analysis: self
                .engine
                .analysis()
                .settings
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone(),
        }
    }

    fn apply_scene(&mut self, state: crate::project::SceneState) {
        self.background = state.background;
        self.studio.solo_clip = None;
        self.studio.fx_target = None;
        self.studio.inspecting_mix = false;
        self.studio.rename_channel = None;
        self.scene_library.cancel_name_edit();
        self.studio.learn = None;
        self.studio.serial = None;
        self.studio.remote = Default::default();
        self.studio.pane_views.clear();
        self.studio.pane_previews.clear();
        self.recording.transition(self.scene_fade());
        self.output.transition(self.scene_fade());
        self.studio.clips.invalidate = true;
        if let Some(midi) = &self.midi_runtime {
            self.midi_controller.reset(&midi.snapshot.load());
        }
        self.inspecting_macro = None;
        self.scene_macros = state.macros.clone().unwrap_or_else(|| {
            crate::macros::scene::SceneMacros::from_legacy(&state.panes, state.selected_pane)
        });
        if self.studio.session.open {
            self.scene_macros.open = false;
        }
        if let Some(ctx) = &self.context {
            crate::macros::clear_clipboard(ctx);
        }
        self.panes = state
            .panes
            .iter()
            .map(|state| {
                let mut pane = ModulePane::new(state.kind);
                pane.restore(state);
                pane
            })
            .collect();
        self.tiles = state.layout;
        self.scene_macros.localize(&self.panes, &self.open_panes());
        self.selected_pane = state.selected_pane;
        self.pane_highlighted = true;
        self.signal_ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .replace_bank(state.signals);
        // Detector/envelope state belongs to the scene; the underlying audio engine
        // and physical input connection remain running throughout the switch.
        if self.signal_runtime.is_some() {
            self.signal_runtime = Some(crate::signals::Runtime::start(
                self.engine.analysis().snapshot.clone(),
                self.midi_runtime.as_ref().unwrap().signals.clone(),
            ));
        }
        *self
            .engine
            .analysis()
            .settings
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = state.analysis;
        self.panel_fullscreen = None;
        self.pending_close = None;
        self.storage.active = "custom".into();
        self.storage.modified = false;
        self.scene_browser = Default::default();
    }

    fn scene_action(&mut self, action: crate::scenes::Action) {
        use crate::scenes::Action;
        if self.schedule_launch(&action) {
            return;
        }
        use crate::scenes::{ClipCommand as ClipEdit, RowCommand as RowEdit};
        // Grid edits can change the meaning of a queued row, including its
        // empty slots. Cancel stale cues before changing the arrangement.
        let rearranges = match action {
            Action::EditRow(_, cmd) => !matches!(cmd, RowEdit::Copy | RowEdit::SelectAll),
            Action::Clip(_, cmd) => matches!(
                cmd,
                ClipEdit::Paste | ClipEdit::Cut | ClipEdit::Delete | ClipEdit::Duplicate
            ),
            Action::DeleteRow(_)
            | Action::Instrument(..)
            | Action::InstrumentPreset(..)
            | Action::DeleteTrack(_)
            | Action::CopyTo(..)
            | Action::Move(..)
            | Action::Capture(..)
            | Action::NewAt(_)
            | Action::PasteAt(_) => true,
            _ => false,
        };
        if rearranges {
            self.studio.transport.cancel();
        }
        if matches!(
            action,
            Action::Launch(_)
                | Action::Row(_)
                | Action::EditRow(..)
                | Action::LaunchEmpty(_)
                | Action::CopyTo(..)
                | Action::Capture(..)
                | Action::NewAt(_)
                | Action::Clip(..)
                | Action::Switch(_)
        ) {
            self.sync_playing_clips();
        }
        if !matches!(
            action,
            Action::Launch(_)
                | Action::MoveTrack(..)
                | Action::DeleteTrack(_)
                | Action::CopyTo(..)
                | Action::LaunchEmpty(_)
                | Action::Row(_)
                | Action::EditRow(..)
                | Action::SelectTrack(_)
                | Action::SetTrackPaneVisible(..)
                | Action::SelectRow
                | Action::AddRow
                | Action::DeleteRow(_)
                | Action::Master
                | Action::Clip(..)
                | Action::Capture(..)
                | Action::Move(..)
                | Action::NewAt(_)
                | Action::Instrument(..)
                | Action::InstrumentPreset(..)
                | Action::PasteAt(_)
                | Action::RenameClip(..)
                | Action::RenameTrack(..)
                | Action::TrackColor(..)
                | Action::EditTrackName(_)
                | Action::EditRowName(_)
                | Action::RenameRow(..)
                | Action::RowColor(..)
        ) {
            self.scenes.store(self.capture_scene());
        }
        let state = match action {
            Action::Clip(id, cmd) => {
                self.clip_command(id, cmd);
                None
            }
            Action::Instrument(kind, slot) => {
                self.instrument_clip(kind, None, slot);
                None
            }
            Action::InstrumentPreset(id, slot) => {
                if let Some(preset) = self.bound_preset(&id)
                    && let PresetContent::Component(settings) = &preset.content
                {
                    self.instrument_clip(settings.kind(), Some(preset), slot);
                }
                None
            }
            Action::Capture(source, slot) => {
                self.capture_clip(source, slot);
                None
            }
            Action::MoveTrack(from, boundary) => {
                self.move_launcher_track(from, boundary);
                return;
            }
            Action::DeleteTrack(c) => {
                if let Some(i) = self.track_pane(c) {
                    self.remove_instrument(i);
                } else if self
                    .scenes
                    .launcher
                    .as_ref()
                    .is_some_and(|grid| c < grid.tracks.len())
                {
                    self.clear_track_clips(c);
                    self.scenes.launcher.as_mut().unwrap().unlink(c);
                }
                self.scene_library.track_focus = None;
                self.scene_library.clips = Default::default();
                self.studio.inspecting_scene = false;
                return;
            }
            Action::LaunchEmpty(slot) => {
                if let Some(grid) = &mut self.scenes.launcher {
                    grid.launch_empty(slot);
                    self.studio.inspecting_scene = false;
                }
                return;
            }
            Action::CopyTo(id, slot) => {
                self.copy_clip_to(id, slot);
                return;
            }
            Action::SelectTrack(i) => {
                self.studio.output_panel = None;
                if self.pane_hidden(i) {
                    self.reveal_pane(i);
                }
                self.selected_pane = i;
                self.pane_highlighted = true;
                self.studio.inspecting_scene = false;
                self.studio.inspecting_mix = false;
                return;
            }
            Action::SetTrackPaneVisible(i, visible) => {
                if !self
                    .tiles
                    .as_ref()
                    .is_some_and(|tree| tree.ids().contains(&i))
                {
                    return;
                }
                self.begin_edit(true);
                if visible {
                    self.reveal_pane(i);
                    self.selected_pane = i;
                    self.pane_highlighted = true;
                    self.studio.inspecting_scene = false;
                    self.studio.inspecting_mix = false;
                    self.inspecting_signal = false;
                    self.inspecting_macro = None;
                } else {
                    let slots = self
                        .canvas_layout()
                        .map_or_else(Vec::new, |tree| tree.ids());
                    for slot in slots {
                        if self.pane_content(slot) == pane_menu::PaneContent::Visualizer(i) {
                            self.close_pane(slot);
                        }
                    }
                }
                self.finish_edit();
                return;
            }
            Action::Master => {
                let open = self.sidebar_open;
                self.inspect_mix(None);
                self.sidebar_open = open;
                return;
            }
            Action::Launch(id) => {
                self.launch_clips(Some(id), 0);
                return;
            }
            Action::Row(row) => {
                self.launch_clips(None, row);
                self.inspect_scene();
                return;
            }
            Action::EditRow(row, command) => {
                self.edit_launcher_row(row, command);
                return;
            }
            Action::SelectRow => {
                self.inspect_scene();
                return;
            }
            Action::AddRow => {
                if let Some(grid) = &mut self.scenes.launcher {
                    grid.add_row();
                }
                return;
            }
            Action::DeleteRow(row) => {
                self.delete_launcher_row(row);
                return;
            }
            Action::EditTrackName(index) => {
                if let Some(pane) = self.panes.get(index) {
                    self.scene_library
                        .rename_track(pane.instance_id(), pane.channel_name());
                }
                return;
            }
            Action::RenameTrack(id, name) => {
                if let Some(i) = self.panes.iter().position(|p| p.instance_id() == id) {
                    self.begin_edit(true);
                    self.panes[i].rename_channel(&name);
                    self.finish_edit();
                }
                return;
            }
            Action::TrackColor(column, color) => {
                let current = self
                    .scenes
                    .launcher
                    .as_ref()
                    .and_then(|grid| grid.tracks.get(column));
                if current.is_some_and(|track| track.color != color) {
                    self.begin_edit(true);
                    self.scenes.launcher.as_mut().unwrap().tracks[column].color = color;
                    self.finish_edit();
                }
                return;
            }
            Action::EditRowName(row) => {
                if let Some(grid) = &self.scenes.launcher {
                    let name = grid.master_row(row).map_or("", |cue| cue.name.as_str());
                    self.scene_library.rename_row(row, name);
                }
                return;
            }
            Action::RenameRow(row, name) => {
                if let Some(grid) = &mut self.scenes.launcher {
                    grid.edit_row(row, |cue| cue.name = name.trim().to_owned());
                }
                return;
            }
            Action::RowColor(row, color) => {
                if let Some(grid) = &mut self.scenes.launcher {
                    for r in self.scene_library.row_selection.targets(row) {
                        grid.edit_row(r, |cue| cue.color = color);
                    }
                }
                return;
            }
            Action::RenameClip(id, name) => {
                if let Some(clip) = self.scenes.launcher.as_mut().and_then(|g| g.clip_mut(id)) {
                    clip.name = name.trim().to_owned();
                }
                return;
            }
            Action::Switch(id) => {
                if id == self.scenes.active_scene {
                    return;
                }
                self.scenes.switch(id)
            }
            Action::PasteAt(slot) => {
                self.paste_clips(slot);
                None
            }
            Action::NewAt(slot) => {
                self.capture_clip(None, slot);
                return;
            }
            Action::New => {
                let Some(slot) = self.scenes.free_slot(0) else {
                    return;
                };
                let state = crate::project::SceneState {
                    background: Default::default(),
                    macros: Some(Default::default()),
                    signals: Default::default(),
                    panes: vec![
                        ModulePane::new_with_palette(
                            crate::visualizer_catalog::season::initial_kind(),
                            self.appearance.default_palette,
                        )
                        .snapshot(),
                    ],
                    layout: self
                        .studio
                        .session
                        .scenes_visible()
                        .then_some(Tile::Pane(0)),
                    selected_pane: 0,
                    analysis: self.capture_scene().analysis,
                };
                let name = format!("Scene {}", self.scenes.next_scene_id);
                self.scenes
                    .insert_at(slot, name, state.clone())
                    .map(|_| state)
            }
            Action::Duplicate => {
                let Some(scene) = self.scenes.current().cloned() else {
                    return;
                };
                let name = format!("{} copy", scene.name.chars().take(24).collect::<String>());
                self.scenes.insert(name, scene.state.clone()).map(|_| {
                    let duplicate = self.scenes.current_mut().unwrap();
                    duplicate.clip_pane = scene.clip_pane;
                    duplicate.color = scene.color;
                    duplicate.fade_seconds = scene.fade_seconds;
                    duplicate.note = scene.note;
                    duplicate.preview = scene.preview;
                    scene.state
                })
            }
            Action::Rename(id, name) => {
                self.scenes.rename(id, &name);
                None
            }
            Action::Move(id, slot) => {
                if let Some(grid) = self.scenes.launcher.as_mut()
                    && grid.move_to(id, slot)
                {
                    self.scene_library.clips.single(grid, slot);
                    self.scene_library.reveal = Some(slot);
                }
                None
            }
            Action::Delete(id) => self.scenes.remove(id),
            Action::Library => {
                self.request_scene_preview(crate::scenes::library::CapturePurpose::Open);
                None
            }
            Action::SavePreset => {
                self.request_scene_preview(crate::scenes::library::CapturePurpose::Save);
                None
            }
        };
        if let Some(state) = state {
            self.apply_scene(state);
            self.studio.inspecting_scene = false;
        }
    }

    fn project_changed(&self, ctx: &egui::Context) -> bool {
        let current = crate::project::Project::capture(self.workspace(ctx));
        self.saved_project
            .as_ref()
            .is_none_or(|saved| serde_json::to_vec(&current).as_ref().ok() != Some(saved))
    }
    fn new_project(&mut self, ctx: &egui::Context) {
        self.new_project_from(ctx, crate::project::Template::Empty);
    }
    fn new_project_from(&mut self, ctx: &egui::Context, template: crate::project::Template) {
        use crate::project::Template;
        let (state, name, note, preview) = match template {
            Template::Factory(index) => {
                let Some(pack) = crate::scenes::packs::all().get(index).filter(|pack| {
                    crate::visualizer_catalog::season::creatable(pack.state.panes[0].kind)
                }) else {
                    return;
                };
                (
                    pack.state.clone(),
                    pack.name,
                    pack.description,
                    crate::scenes::packs::scene_preview(index),
                )
            }
            Template::Empty | Template::Analyzer => {
                let kinds = if template == Template::Analyzer {
                    vec![
                        ModuleKind::Spectrum,
                        ModuleKind::Oscilloscope,
                        ModuleKind::Waveform,
                        ModuleKind::Spectrogram,
                    ]
                } else {
                    vec![crate::visualizer_catalog::season::initial_kind()]
                };
                (
                    crate::project::SceneState {
                        background: Default::default(),
                        macros: Some(Default::default()),
                        signals: Default::default(),
                        panes: kinds
                            .into_iter()
                            .map(|kind| {
                                ModulePane::new_with_palette(kind, self.appearance.default_palette)
                                    .snapshot()
                            })
                            .collect(),
                        layout: (template == Template::Analyzer).then(Tile::default_view),
                        selected_pane: 0,
                        analysis: Default::default(),
                    },
                    if template == Template::Analyzer {
                        "Audio analyzer"
                    } else {
                        "Scene 1"
                    },
                    "",
                    None,
                )
            }
        };
        self.recording.stop();
        self.output.close();
        self.history = Default::default();
        self.scene_library.reset_project();
        self.media_browser = Default::default();
        self.reset_clip_editor();
        self.scenes = crate::scenes::Book::new(state.clone());
        if let Some(scene) = self.scenes.current_mut() {
            scene.name = name.into();
            scene.note = note.into();
            scene.preview = preview;
        }
        self.apply_scene(state);
        self.scenes.store(self.capture_scene());
        self.project_dialog = Default::default();
        self.recovered_workspace = false;
        self.studio.instrument_macros = false;
        self.finish_project_browser();
        self.saved_project =
            serde_json::to_vec(&crate::project::Project::capture(self.workspace(ctx))).ok();
        if template != Template::Empty {
            self.sidebar_open = false;
        }
    }
    fn request_project_replacement(
        &mut self,
        ctx: &egui::Context,
        replacement: crate::project::Replacement,
    ) {
        self.project_dialog.pending = Some(replacement);
        if self.saving.is_some() {
            self.project_dialog.waiting_for_save = true;
        } else if !self.project_changed(ctx) {
            self.finish_project_replacement(ctx);
        }
    }
    fn confirm_project_replacement(&mut self, ctx: &egui::Context) {
        if self.project_dialog.pending.is_none() || self.saving.is_some() {
            return;
        }
        if self.project_dialog.waiting_for_save {
            if !self.project_changed(ctx) {
                self.finish_project_replacement(ctx);
                return;
            }
            if self.project_dialog.open {
                return;
            }
            self.project_dialog.waiting_for_save = false;
        }
        let mut choice = 0;
        let modal =
            crate::workspace_ui::modal(ctx, egui::Id::new("replace-project")).show(ctx, |ui| {
                ui.set_width(410.0_f32.min((ctx.content_rect().width() - 60.).max(250.)));
                let name = self
                    .project_dialog
                    .current_path
                    .as_deref()
                    .map(project_browser::project_title)
                    .unwrap_or_else(|| "Untitled".into());
                ui.heading("Save project changes?");
                ui.add_space(7.);
                ui.label(format!("Save “{name}” before switching projects?"));
                ui.weak("Unsaved changes to this project and its scenes will be lost.");
                ui.add_space(18.);
                ui.spacing_mut().button_padding = Vec2::new(12., 6.);
                ui.horizontal(|ui| {
                    if ui.button("Discard changes").clicked() {
                        choice = 2;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Save all scenes")
                                        .color(egui::Color32::BLACK),
                                )
                                .fill(self.theme.accent),
                            )
                            .clicked()
                        {
                            choice = 1;
                        }
                        if ui.button("Cancel").clicked() {
                            choice = 3;
                        }
                    });
                });
            });
        if modal.should_close() && choice == 0 {
            choice = 3;
        }
        if choice == 1 {
            self.project_action(ctx, crate::project_menu::Action::Save);
            self.project_dialog.waiting_for_save =
                self.project_dialog.open || self.saving.is_some();
        }
        if choice == 2 || (choice == 1 && self.saving.is_none() && !self.project_changed(ctx)) {
            self.finish_project_replacement(ctx);
        } else if choice == 3 {
            self.project_dialog.pending = None;
            self.project_dialog.waiting_for_save = false;
        }
    }
    fn finish_project_replacement(&mut self, ctx: &egui::Context) {
        self.project_dialog.waiting_for_save = false;
        self.project_dialog.open = false;
        match self.project_dialog.pending.take() {
            Some(crate::project::Replacement::New(crate::project::Template::Empty)) => {
                self.new_project(ctx)
            }
            Some(crate::project::Replacement::New(template)) => {
                self.new_project_from(ctx, template)
            }
            Some(crate::project::Replacement::Open(path)) => self.open_project(&path),
            Some(crate::project::Replacement::Previous(path)) => self.open_previous_project(&path),
            None => {}
        }
    }

    fn project_controls(&mut self, ctx: &egui::Context) {
        if !self.project_dialog.open {
            self.confirm_project_replacement(ctx);
            return;
        }
        if self.project_dialog.path.is_empty() {
            self.project_dialog.path = self
                .storage
                .dir
                .join("Projects/Untitled.symphos.json")
                .display()
                .to_string();
        }
        let mut cancel = false;
        let mut save = false;
        let mut open = false;
        let dialog = &mut self.project_dialog;
        let modal =
            crate::workspace_ui::modal(ctx, egui::Id::new("project-file-dialog")).show(ctx, |ui| {
                ui.set_width(560.0_f32.min((ctx.content_rect().width() - 40.0).max(220.0)));
                ui.heading(if dialog.choose_open {
                    "Open project"
                } else {
                    "Save project"
                });
                ui.label(if dialog.choose_open {
                    "Choose a project folder or .symphos.json document."
                } else {
                    "Save all scenes and media in a project folder."
                });
                ui.add(egui::TextEdit::singleline(&mut dialog.path).desired_width(f32::INFINITY));
                if !dialog.message.is_empty() {
                    ui.label(&dialog.message);
                }
                if dialog.confirm_save {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        "Replace the existing project? Its previous valid revision will be kept.",
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Replace file").clicked() {
                            save = true;
                            dialog.confirm_save = false;
                        }
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        if ui
                            .button(if dialog.choose_open { "Open" } else { "Save" })
                            .clicked()
                            && !dialog.path.trim().is_empty()
                        {
                            if dialog.choose_open {
                                open = true;
                            } else {
                                let chosen = std::path::Path::new(&dialog.path);
                                let resolved = if dialog.current_path.as_deref() == Some(chosen) {
                                    chosen.to_owned()
                                } else {
                                    crate::project::Project::normalize_save_path(chosen)
                                };
                                if resolved.exists()
                                    && dialog.current_path.as_ref() != Some(&resolved)
                                {
                                    dialog.confirm_save = true;
                                } else {
                                    save = true;
                                }
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                    });
                }
            });
        if cancel || modal.should_close() {
            self.project_dialog.open = false;
            self.project_dialog.confirm_save = false;
            if self.project_dialog.waiting_for_save {
                self.project_dialog.waiting_for_save = false;
                self.project_dialog.pending = None;
            }
        } else if save {
            let path = std::path::PathBuf::from(&self.project_dialog.path);
            let path = if self.project_dialog.current_path.as_ref() == Some(&path) {
                path
            } else {
                crate::project::Project::normalize_save_path(&path)
            };
            self.save_project(ctx, &path);
        } else if open {
            self.project_dialog.open = false;
            let path = std::path::PathBuf::from(&self.project_dialog.path);
            self.request_project_replacement(ctx, crate::project::Replacement::Open(path));
        }
    }

    fn save_project(&mut self, ctx: &egui::Context, path: &std::path::Path) {
        if self.saving.is_some() {
            self.storage.notice = Some("Save in progress. Save again when it finishes.".into());
            return;
        }
        let snapshot = self.workspace(ctx);
        let dest = path.to_owned();
        let wake = ctx.clone();
        let job = std::thread::Builder::new()
            .name("project-save".into())
            .spawn(move || {
                let project = crate::project::Project::capture(snapshot);
                let result = project.save(&dest).and_then(|()| {
                    let baseline = serde_json::to_vec(&project).map_err(|e| e.to_string())?;
                    Ok((project, baseline))
                });
                wake.request_repaint();
                result
            });
        match job {
            Ok(worker) => {
                self.project_dialog.open = false;
                self.saving = Some(ProjectSave {
                    path: path.to_owned(),
                    worker,
                });
                ctx.request_repaint();
            }
            Err(error) => {
                self.project_dialog.message = error.to_string();
                self.project_dialog.open = true;
            }
        }
    }

    fn finish_save(&mut self, ctx: &egui::Context) {
        let Some(ProjectSave { path, worker }) = self.saving.take() else {
            return;
        };
        let path = path.as_path();
        match worker
            .join()
            .unwrap_or_else(|_| Err("Project save worker stopped unexpectedly.".into()))
        {
            Ok((project, baseline)) => {
                // Only acknowledge the revision captured when Save was pressed.
                self.saved_project = Some(baseline);
                self.project_dialog.message = "All scenes saved.".into();
                let normalized = path.canonicalize().unwrap_or_else(|_| path.to_owned());
                self.project_dialog.current_path = Some(normalized.clone());
                self.project_dialog.open = false;
                self.remember_project(&normalized, &project);
                if !self.project_dialog.waiting_for_save
                    && self.project_dialog.pending.is_none()
                    && !self.scene_library.busy()
                    && let Some(rect) = self.scene_library.canvas
                {
                    self.project_browser.request_preview(ctx, path, rect);
                }
            }
            Err(e) => {
                self.project_dialog.message = e;
                self.project_dialog.choose_open = false;
                self.project_dialog.open = true;
            }
        }
    }
    fn open_project(&mut self, path: &std::path::Path) {
        self.open_project_version(path, false);
    }
    fn open_previous_project(&mut self, path: &std::path::Path) {
        self.open_project_version(path, true);
    }
    fn open_project_version(&mut self, path: &std::path::Path, previous: bool) {
        let resolved = crate::project::Project::resolve_open_path(path);
        let normalized = match resolved {
            Ok(path) => path.canonicalize().unwrap_or(path),
            Err(error) => {
                self.project_dialog.path = path.display().to_string();
                self.project_open_error(error);
                return;
            }
        };
        let source = if previous {
            crate::project::Project::backup_path(&normalized)
        } else {
            normalized.clone()
        };
        match crate::project::Project::open(&source) {
            Ok(project) => {
                self.recording.stop();
                self.output.close();
                self.history = Default::default();
                self.saved_project = if previous {
                    None
                } else {
                    serde_json::to_vec(&project).ok()
                };
                self.scene_library.reset_project();
                self.media_browser = Default::default();
                if previous {
                    let parent = normalized.parent().unwrap_or(std::path::Path::new("."));
                    let name = normalized.file_name().unwrap_or_default().to_string_lossy();
                    let name = name
                        .strip_suffix(".symphos.json")
                        .or_else(|| name.strip_suffix(".json"))
                        .unwrap_or(&name);
                    self.project_dialog.path = parent
                        .join(format!("{name} Recovered.symphos.json"))
                        .display()
                        .to_string();
                } else {
                    self.remember_project(&normalized, &project);
                }
                self.reset_clip_editor();
                self.scenes = project.scenes;
                let state = self
                    .scenes
                    .current()
                    .expect("validated project has an active scene")
                    .state
                    .clone();
                self.apply_scene(state);
                if self.scenes.active_clip_only {
                    self.show_clip();
                }
                self.project_dialog.message = if previous {
                    "Previous save opened. Save As to keep this revision as a separate project."
                        .into()
                } else {
                    "Project opened.".into()
                };
                self.project_dialog.current_path = if previous { None } else { Some(normalized) };
                self.project_dialog.open = false;
                self.recovered_workspace = false;
                self.studio.instrument_macros = false;
                self.finish_project_browser();
                if previous {
                    self.storage.notice = Some(self.project_dialog.message.clone());
                }
            }
            Err(error) => {
                self.project_dialog.path = normalized.display().to_string();
                self.project_open_error(error);
            }
        }
    }
    fn project_open_error(&mut self, error: String) {
        self.project_dialog.message = error;
        self.project_dialog.choose_open = true;
        self.project_dialog.open = true;
    }
    fn remember_project(&mut self, path: &std::path::Path, project: &crate::project::Project) {
        self.project_dialog.path = path.display().to_string();
        self.project_browser
            .remember(&self.storage.dir, path, project);
    }
    fn project_action(&mut self, ctx: &egui::Context, action: crate::project_menu::Action) {
        use crate::project_menu::Action;
        if self.saving.is_some() && matches!(action, Action::Save | Action::SaveAs) {
            self.storage.notice = Some("Project save in progress.".into());
            return;
        }
        if action == Action::Settings {
            self.settings_window.open = true;
            return;
        }
        if action == Action::New {
            self.request_project_replacement(
                ctx,
                crate::project::Replacement::New(crate::project::Template::Empty),
            );
            return;
        }
        if action == Action::Save
            && let Some(path) = self.project_dialog.current_path.clone()
        {
            self.save_project(ctx, &path);
            return;
        }
        self.project_dialog.confirm_save = false;
        self.project_dialog.choose_open = action == Action::Open;
        #[cfg(target_os = "macos")]
        {
            let save = action != Action::Open;
            let initial = if self.project_dialog.path.is_empty() {
                let projects = self.storage.dir.join("Projects");
                let _ = std::fs::create_dir_all(&projects);
                projects.join("Untitled.symphos.json").display().to_string()
            } else {
                self.project_dialog.path.clone()
            };
            if let Some(path) = crate::project_menu::choose(save, &initial) {
                if save {
                    let normalized = crate::project::Project::normalize_save_path(&path);
                    if normalized.exists()
                        && self.project_dialog.current_path.as_ref() != Some(&normalized)
                    {
                        self.project_dialog.path = normalized.display().to_string();
                        self.project_dialog.confirm_save = true;
                        self.project_dialog.open = true;
                    } else {
                        self.save_project(ctx, &normalized);
                    }
                } else {
                    self.request_project_replacement(ctx, crate::project::Replacement::Open(path));
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = ctx;
            self.project_dialog.open = true;
            self.project_dialog.message.clear();
        }
    }

    fn reset_capture(&mut self) {
        self.engine.analysis().clear_history();
        for pane in &mut self.panes {
            pane.reset_capture();
        }
    }
    fn reset_modules(&mut self) {
        self.engine.analysis().clear_history();
        for pane in &mut self.panes {
            pane.reset();
        }
    }

    fn process_audio_events(&mut self) {
        let events: Vec<_> = self.engine.drain_events().collect();
        let mut sources_changed = false;
        for event in events {
            match event {
                AudioEvent::Sources(sources) => {
                    self.sources = sources;
                    sources_changed = true;
                }
                AudioEvent::Status(status) => {
                    if let AudioStatus::Error(message) = &status {
                        crate::issues::record("Audio capture", message);
                    }
                    if matches!(
                        status,
                        AudioStatus::Connecting | AudioStatus::Idle | AudioStatus::Error(_)
                    ) {
                        self.reset_capture();
                    }
                    self.status = status;
                }
            }
        }
        // Discovery arrives incrementally. Prefer speakers when they appear,
        // but never override an explicit choice (including a microphone).
        if sources_changed
            && (!self.project_browser.first_launch || self.project_browser.audio_requested)
            && let Some(source) = default_output_source(
                &self.sources,
                self.selected_node.as_deref(),
                self.source_manually_selected,
            )
            .cloned()
        {
            self.selected_node = Some(source.node_name.clone());
            self.status = AudioStatus::Connecting;
            self.reset_capture();
            self.engine.select_source(source);
        }
    }

    fn refresh_theme(&mut self, context: &egui::Context) {
        #[cfg(feature = "development")]
        if self.development.is_some() {
            return;
        }
        if self.last_theme_check.elapsed() < THEME_REFRESH_INTERVAL {
            return;
        }
        self.last_theme_check = Instant::now();
        let Some(theme) = AppTheme::load_current_omarchy() else {
            return;
        };
        self.automatic_theme = theme;
        self.apply_appearance(context);
    }

    fn apply_appearance(&mut self, context: &egui::Context) {
        let theme = self.appearance.theme.resolve(&self.automatic_theme);
        crate::window_chrome::apply(
            &theme,
            self.panel_fullscreen
                .filter(|_| !self.scene_library.open)
                .map(|_| self.background),
        );
        if self.theme != theme {
            self.theme = theme;
            apply_style(context, &self.theme);
            context.request_repaint();
        }
        let scale = self.appearance.ui_scale.unwrap_or(self.automatic_scale);
        if (context.zoom_factor() - scale).abs() > 0.001 {
            context.set_zoom_factor(scale);
        }
    }

    fn connect_audio_source(&mut self, source: AudioSource) {
        self.source_manually_selected = true;
        self.selected_node = Some(source.node_name.clone());
        self.status = AudioStatus::Connecting;
        self.engine.select_source(source);
        self.reset_capture();
    }

    fn source_selector(&mut self, ui: &mut egui::Ui) -> egui::Response {
        let (response, choice) = audio_source_picker(
            ui,
            &self.sources,
            self.selected_node.as_deref(),
            ui.available_width(),
        );
        if let Some(source) = choice
            && self.selected_node.as_deref() != Some(source.node_name.as_str())
        {
            self.connect_audio_source(source);
        }
        response
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, frame: &AnalysisFrame) {
        visualizer_inspector::style(ui, &self.theme);
        ui.data_mut(|d| d.insert_temp(egui::Id::new(crate::modules::FLAT_INSPECTOR), true));
        ui.data_mut(|data| data.insert_temp(egui::Id::new("inspector-bounds"), ui.max_rect()));
        let state = if self.panes[self.selected_pane].is_frozen() {
            "Paused"
        } else if self.panes[self.selected_pane].is_media() {
            "Media"
        } else if matches!(self.status, AudioStatus::Streaming) {
            "Live"
        } else {
            "Waiting"
        };
        let mut metadata = format!("Panel {} · {state}", self.selected_pane + 1);
        if frame.sample_rate > 0 && !self.panes[self.selected_pane].is_media() {
            metadata.push_str(&format!(
                " · {} kHz",
                egui::emath::format_with_decimals_in_range(
                    frame.sample_rate as f64 / 1000.0,
                    0..=1
                )
            ));
        }
        let pane = &self.panes[self.selected_pane];
        let kind = pane.visualizer_name();
        let header = if pane.channel_name().is_empty() || pane.channel_name() == kind {
            settings_header(ui, pane.kind, &kind, &metadata)
        } else {
            workspace_ui::sidebar_header(
                ui,
                pane.kind.icon(),
                pane.channel_name(),
                &kind,
                &metadata,
                "Close the component inspector",
            )
        };
        if header.clicked() {
            self.sidebar_open = false;
        }
        crate::macros::mapping_banner(ui);
        if !self.panes[self.selected_pane].is_media() {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(10, 4))
                .show(ui, |ui| {
                    let audio_inputs = self
                        .signal_ui
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .bank
                        .audio_inputs
                        .clone();
                    crate::modules::property_row(ui, "Driven by", |ui| {
                        crate::signals::audio::connection_picker(
                            ui,
                            &mut self.panes[self.selected_pane].audio_input,
                            &audio_inputs,
                        );
                    });
                    ui.add_space(4.0);
                    self.panes[self.selected_pane].response_controls(ui);
                    let connected = {
                        let panel = self.signal_ui.lock().unwrap_or_else(|e| e.into_inner());
                        match self.panes[self.selected_pane].audio_input {
                            crate::signals::audio::Connection::Main => true,
                            crate::signals::audio::Connection::Input(id) => {
                                panel.bank.audio_inputs.iter().any(|bus| bus.id == id)
                            }
                            crate::signals::audio::Connection::Off => false,
                        }
                    };
                    if self.panes[self.selected_pane].tune_response(ui, connected) {
                        self.inspect_audio_signal(self.selected_pane);
                    }
                });
        }
        // Identity and routing stay pinned above the shared tabs and body.
        let menu = visualizer_inspector::tabs(ui, &mut self.panes[self.selected_pane]);
        crate::dropdown::context_popup(ui, egui::Popup::menu(&menu))
            .show(|ui| self.component_actions_contents(ui));
        let content_rect = ui.available_rect_before_wrap();
        let mut properties = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("inspector-properties")
                .max_rect(content_rect),
        );
        properties.set_clip_rect(content_rect.intersect(ui.clip_rect()));
        properties.data_mut(|d| d.insert_temp(egui::Id::new("inspector-bounds"), content_rect));
        settings_scroll_area(self.selected_pane, &self.panes[self.selected_pane]).show(
            &mut properties,
            |ui| {
                ui.push_id(self.selected_pane, |ui| {
                    ui.data_mut(|d| {
                        d.insert_temp(
                            egui::Id::new("parameter-context"),
                            format!(
                                "Pane {} · {}",
                                self.selected_pane + 1,
                                self.panes[self.selected_pane].kind.label()
                            ),
                        )
                    });
                    self.panes[self.selected_pane].background = self.background;
                    self.panes[self.selected_pane].inspector_controls(ui, frame);
                    self.background = self.panes[self.selected_pane].background;
                });
            },
        );
        ui.data_mut(|data| {
            data.remove::<bool>(egui::Id::new(crate::modules::FLAT_INSPECTOR));
            data.remove::<Rect>(egui::Id::new("inspector-bounds"));
            data.remove::<crate::macros::InspectorIndicators>(egui::Id::new(
                crate::macros::INDICATORS,
            ));
            data.remove::<crate::macros::ParameterContext>(egui::Id::new(crate::macros::CONTEXT));
        });
    }

    fn toggle_fullscreen(&mut self, context: &egui::Context) {
        self.fullscreen = !self.fullscreen;
        context.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
    }

    fn toggle_panel_fullscreen(&mut self, index: usize, _now: Instant) {
        self.fullscreen_macros = false;
        self.panel_fullscreen = if self.panel_fullscreen == Some(index) {
            None
        } else {
            Some(index)
        };
        self.selected_pane = index;
        self.pane_highlighted = true;
    }

    fn toggle_focused_panel_fullscreen(&mut self, ctx: &egui::Context, now: Instant) {
        if self.studio.master_view {
            self.studio.master_view = false;
        } else if self.panel_fullscreen.is_none()
            && self.studio.master_pane.is_some()
            && ctx.memory(|m| m.has_focus(master_pane::monitor_focus()))
        {
            self.studio.master_view = true;
        } else if self.tiles.is_some() {
            self.toggle_panel_fullscreen(self.selected_pane, now);
        }
    }

    fn inspect_panel(&mut self, index: usize) {
        self.studio.output_panel = None;
        self.studio.inspecting_mix = false;
        self.studio.inspecting_scene = false;
        self.inspecting_signal = false;
        self.inspecting_macro = None;
        self.selected_pane = index;
        self.pane_highlighted = true;
        self.sidebar_open = true;
        self.panel_fullscreen = None;
    }

    fn macro_scope(&self) -> (u64, u64) {
        if !self.studio.instrument_macros {
            return (
                egui::Id::new(("project-macros", self.media_browser.scope)).value(),
                self.scenes.active_scene,
            );
        }
        let pane = &self.panes[self.selected_pane];
        (
            egui::Id::new((
                self.media_browser.scope,
                pane.instance_id(),
                pane.kind as usize,
                &pane.external.active,
            ))
            .value(),
            self.scenes.active_scene,
        )
    }

    fn process_macro_mapping(&mut self, ctx: &egui::Context) {
        if self.tiles.is_none() {
            return;
        }
        if let Some(outcome) = crate::macros::process_mapping_request(
            ctx,
            self.macro_scope(),
            self.scene_macros.edit_slots_mut(
                !self.studio.instrument_macros,
                &self.panes[self.selected_pane].target_context(),
            ),
            if self.studio.instrument_macros {
                std::slice::from_ref(&self.panes[self.selected_pane])
            } else {
                &self.panes
            },
        ) {
            use crate::macros::MappingOutcome;
            match outcome {
                MappingOutcome::Armed => self.inspect_panel(self.selected_pane),
                MappingOutcome::Assigned(index) | MappingOutcome::Reveal(index) => {
                    self.studio.session.open = false;
                    self.studio.output_panel = None;
                    self.signal_ui
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .show_signals = false;
                    self.scene_macros.open = true;
                    self.inspecting_macro = Some(index);
                    self.inspecting_signal = false;
                    self.studio.inspecting_mix = false;
                    self.studio.inspecting_scene = false;
                    self.sidebar_open = true;
                    self.panel_fullscreen = None;
                    ctx.data_mut(|d| {
                        d.insert_temp(egui::Id::new(crate::macros::REVEAL_SELECTION), index)
                    });
                    for pane in &mut self.panes {
                        pane.set_scene_macros(&self.scene_macros);
                    }
                }
                MappingOutcome::Cancelled => {}
            }
        }
    }

    fn handle_shortcut(&mut self, ctx: &egui::Context, frame: &AnalysisFrame, now: Instant) {
        use crate::shortcuts::Action;
        if self.project_browser.open
            || self.project_dialog.open
            || self.project_dialog.pending.is_some()
            || self.scene_library.busy()
            || self.settings_window.open
            || crate::color_picker::is_open(ctx)
        {
            return; // The modal owns Escape and blocks workspace shortcuts.
        }
        if (self.studio.session.open && self.scene_library.editing_name())
            || self.studio.rename_channel.is_some()
        {
            return;
        }
        if self.studio.remote.active && !crate::shortcuts::editing_text(ctx) {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                self.toggle_midi_map(ctx);
                return;
            }
            if ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                    || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace)
            }) {
                self.remove_selected_mapping();
                return;
            }
        }
        if crate::macros::cancel_mapping_shortcut(ctx) {
            return;
        }
        // The pending media request owns Escape before browser navigation.
        if self.panel_fullscreen.is_none()
            && self.media_browser.picking_for.is_some()
            && !self.manager.modal_open()
            && !egui::Popup::is_any_open(ctx)
            && ctx.input_mut(|input| {
                input.focused && input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
            })
        {
            self.media_browser.picking_for = None;
            self.media_browser.picking_kind = None;
            return;
        }
        if !self.workspace_menu_blocked(ctx)
            && !egui::Popup::is_any_open(ctx)
            && ctx.dragged_id().is_none()
            && !ctx.input(|i| i.pointer.any_down())
        {
            if self.panel_fullscreen.is_none() && self.manager.browser_shortcut(ctx, &self.storage)
            {
                return;
            }
            if self.studio.transport.cancel_shortcut(ctx)
                || self.scene_shortcut(ctx)
                || self.delete_focused_pane(ctx)
            {
                return;
            }
        }
        if self.studio.output_panel.is_none()
            && (self.inspecting_signal || self.inspecting_macro.is_some())
            && self.panel_fullscreen.is_none()
            && !self.workspace_menu_blocked(ctx)
            && !egui::Popup::is_any_open(ctx)
            && ctx.memory(|memory| memory.focused().is_none())
        {
            let direction = ctx.input_mut(|input| {
                if !input.focused || input.modifiers.any() {
                    return None;
                }
                let key = input.events.iter().find_map(|event| match event {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } if !modifiers.any()
                        && matches!(
                            key,
                            egui::Key::ArrowLeft
                                | egui::Key::ArrowUp
                                | egui::Key::ArrowRight
                                | egui::Key::ArrowDown
                        ) =>
                    {
                        Some(*key)
                    }
                    _ => None,
                })?;
                input.consume_key(egui::Modifiers::NONE, key);
                Some(matches!(key, egui::Key::ArrowRight | egui::Key::ArrowDown))
            });
            if let Some(forward) = direction {
                // Egui also uses arrows for widget focus. This gesture belongs
                // to the selected channel rather than an inspector control.
                ctx.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
                if let Some(index) = self.inspecting_macro {
                    let next = if forward {
                        (index + 1).min(11)
                    } else {
                        index.saturating_sub(1)
                    };
                    self.inspecting_macro = Some(next);
                    ctx.data_mut(|data| {
                        data.insert_temp(egui::Id::new(crate::macros::REVEAL_SELECTION), next)
                    });
                } else {
                    self.signal_ui
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .select_relative(forward);
                }
                return;
            }
        }
        if self.studio.output_panel.is_none()
            && (self.inspecting_signal || self.inspecting_macro.is_some())
            && self.panel_fullscreen.is_none()
            && !self.workspace_menu_blocked(ctx)
            && !crate::shortcuts::editing_text(ctx)
            && !crate::colors::gradient_has_focus(ctx)
            && !egui::Popup::is_any_open(ctx)
            && ctx.input_mut(|input| {
                input.focused
                    && (input.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                        || input.consume_key(egui::Modifiers::NONE, egui::Key::Backspace))
            })
        {
            if let Some(index) = self.inspecting_macro {
                crate::macros::delete_scene_slot(
                    ctx,
                    &format!("instrument-{:?}", self.macro_scope()),
                    self.scene_macros.edit_slots_mut(
                        !self.studio.instrument_macros,
                        &self.panes[self.selected_pane].target_context(),
                    ),
                    index,
                );
                for pane in &mut self.panes {
                    pane.set_scene_macros(&self.scene_macros);
                }
            } else {
                self.signal_ui
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .delete_selection();
            }
            return;
        }
        if self.panel_fullscreen.is_some()
            && ctx.input_mut(|input| {
                input.focused && input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
            })
        {
            self.panel_fullscreen = None;
            egui::Popup::close_all(ctx);
            return;
        }
        if self.studio.master_view
            && !self.workspace_menu_blocked(ctx)
            && !egui::Popup::is_any_open(ctx)
            && ctx.input_mut(|input| {
                input.focused && input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
            })
        {
            self.studio.master_view = false;
            return;
        }
        if self.tiles.is_none() {
            match crate::shortcuts::take_action(ctx, self.manager.modal_open()) {
                Some(Action::PanelFullscreen) => self.toggle_focused_panel_fullscreen(ctx, now),
                Some(Action::Fullscreen) => self.toggle_fullscreen(ctx),
                Some(Action::Help) => self.help_open = !self.help_open,
                Some(Action::Browser) => {
                    self.menu_action(ctx, crate::project_menu::Action::Components)
                }
                Some(Action::Sidebar) => {
                    self.menu_action(ctx, crate::project_menu::Action::Inspector)
                }
                Some(Action::MidiMap) => self.toggle_midi_map(ctx),
                Some(Action::Performance) => self.toggle_macros(),
                Some(Action::Bindings) => self.show_shortcuts = true,
                Some(Action::Settings) => self.settings_window.open = true,
                _ => {}
            }
            return;
        }
        let live = matches!(self.status, AudioStatus::Streaming)
            && self.selected_node.is_some()
            && frame.sequence > 0
            && self.engine.analysis().is_current(frame);
        match crate::shortcuts::take_action(
            ctx,
            self.show_shortcuts
                || self.show_issues
                || self.show_inspector
                || self.manager.modal_open(),
        ) {
            Some(Action::Pause)
                if live
                    || self.panes[self.selected_pane].is_frozen()
                    || self.panes[self.selected_pane].is_media() =>
            {
                self.panes[self.selected_pane].toggle_freeze(frame, now)
            }
            Some(Action::PauseAll) => {
                let ids = self.open_panes();
                let pause = ids.iter().any(|id| !self.panes[*id].is_frozen());
                for id in ids {
                    let pane = &mut self.panes[id];
                    if pane.is_frozen() != pause && (live || pane.is_frozen() || pane.is_media()) {
                        pane.toggle_freeze(frame, now);
                    }
                }
            }
            Some(Action::MidiMap) => self.toggle_midi_map(ctx),
            Some(Action::Performance) => self.toggle_macros(),
            Some(Action::Browser) => self.menu_action(ctx, crate::project_menu::Action::Components),
            Some(Action::Sidebar) => self.menu_action(ctx, crate::project_menu::Action::Inspector),
            Some(Action::Inspect) => self.inspect_panel(self.selected_pane),
            Some(Action::PanelFullscreen) => self.toggle_focused_panel_fullscreen(ctx, now),
            Some(Action::Fullscreen) => self.toggle_fullscreen(ctx),
            Some(Action::Help) => self.help_open = !self.help_open,
            Some(Action::Bindings) => self.show_shortcuts = true,
            Some(Action::Settings) => self.settings_window.open = true,
            Some(Action::CopySettings) => {
                self.settings_clipboard = Some(self.panes[self.selected_pane].export_settings())
            }
            Some(Action::PasteSettings) => self.paste_module_settings(),
            Some(Action::Pane(index)) if index < self.open_panes().len() => {
                let index = self.open_panes()[index];
                self.selected_pane = index;
                self.pane_highlighted = true;
                if self.panel_fullscreen.is_some() {
                    self.panel_fullscreen = Some(index);
                }
            }
            _ => {}
        }
    }

    fn paste_module_settings(&mut self) {
        if let Some(settings) = &self.settings_clipboard {
            if !self.panes[self.selected_pane].paste_settings(settings) {
                crate::issues::record(
                    "Paste settings",
                    &format!(
                        "Clipboard contains {} settings; select a matching module before pasting.",
                        settings.kind().label()
                    ),
                );
            }
        } else {
            crate::issues::record("Paste settings", "No module settings have been copied yet.");
        }
    }

    fn pane(&mut self, ui: &mut egui::Ui, index: usize, rect: Rect, frame: &AnalysisFrame) {
        let presentation = self.panel_fullscreen == Some(index);
        let content = self.pane_content(index);
        let source = match content {
            pane_menu::PaneContent::Visualizer(source) => source,
            pane_menu::PaneContent::Master => index,
        };
        self.panes[source].background = self.background;
        let pane_started = self.performance.open.then(Instant::now);
        let live = matches!(self.status, AudioStatus::Streaming)
            && self.selected_node.is_some()
            && frame.sequence > 0
            && self.engine.analysis().is_current(frame);
        // One background spans the entire pane. Header and chart annotations have
        // their own layout; full-canvas visualizers render right up to the edge.
        if presentation {
            self.background.paint(ui, rect);
        } else {
            self.background.paint_rounded(
                ui,
                rect,
                if self.appearance.show_panel_gaps {
                    7
                } else {
                    0
                },
            );
        }
        let focus = ui.interact(
            rect,
            self.pane_focus_id(index),
            Sense::focusable_noninteractive(),
        );
        // A camera drag must not switch inspector context at pointer-down.
        // Only a completed click selects the visual component's inspector.
        if ui.input(|input| {
            input.pointer.any_click()
                && input
                    .pointer
                    .interact_pos()
                    .is_some_and(|pos| rect.contains(pos))
        }) && ui.rect_contains_pointer(rect)
        {
            if ui.input(|i| i.pointer.primary_clicked()) {
                focus.request_focus();
                self.pane_highlighted = true;
            }
            if content == pane_menu::PaneContent::Master {
                self.inspect_mix(None);
            } else {
                self.studio.output_panel = None;
                self.selected_pane = source;
                self.studio.inspecting_mix = false;
                self.studio.inspecting_scene = false;
                self.inspecting_signal = false;
                self.inspecting_macro = None;
            }
        }
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("pane", index))
                .max_rect(rect),
        );
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        workspace_ui::pane_header_spacing(&mut child);
        child.visuals_mut().override_text_color = Some(contrasting_color(
            self.background.sample([0.5, 0.0]),
            self.theme.foreground,
            Color32::from_gray(25),
        ));
        // Full-canvas visualizers continue beneath the transparent header. Leave
        // chart annotations below it so axes and instrument labels stay readable.
        let mut canvas = rect;
        let instrument = matches!(
            self.panes[source].kind,
            ModuleKind::Spectrum
                | ModuleKind::Waveform
                | ModuleKind::Spectrogram
                | ModuleKind::Stereometer
                | ModuleKind::Oscilloscope
        );
        if !presentation && content != pane_menu::PaneContent::Master && instrument {
            canvas.min.y += 24.0 + child.spacing().item_spacing.y + 3.0;
        }
        let background_id = egui::Id::new(crate::background::PANE_PAINTED);
        let previous_background = child.data_mut(|d| {
            let previous = d.get_temp::<bool>(background_id);
            d.insert_temp(background_id, true);
            previous
        });
        let presentation_id = egui::Id::new(crate::modules::PRESENTATION);
        let previous_presentation = child.data_mut(|d| {
            let previous = d.get_temp::<bool>(presentation_id);
            d.insert_temp(presentation_id, presentation);
            previous
        });
        #[cfg(test)]
        child.data_mut(|d| d.insert_temp(egui::Id::new(("test-pane-canvas", index)), canvas));
        let aspect = self.recording.master_aspect();
        let pixels_per_point = child.ctx().pixels_per_point();
        if content == pane_menu::PaneContent::Master {
            let preview = self
                .studio
                .master_preview
                .as_mut()
                .unwrap_or(&mut self.output);
            preview.note_preview(rect, pixels_per_point, aspect);
            preview.monitor(&mut child, rect);
        } else if !self.track_blank(source) && canvas.width() >= 24.0 && canvas.height() >= 24.0 {
            let id = self.panes[source].instance_id();
            let interactive = index == source || child.rect_contains_pointer(canvas);
            let fill = !instrument && !self.panes[source].is_media();
            let mut rendered = false;
            // A shared layer is rendered at the largest displayed size, even
            // if its Master thumbnail is currently small.
            if self.recording.has_pane(id) {
                rendered = self
                    .recording
                    .preview_pane(&mut child, canvas, id, interactive, fill);
            } else if self.output.has_pane(id) {
                self.output.note_preview(canvas, pixels_per_point, aspect);
                rendered = self
                    .output
                    .preview(&mut child, canvas, id, interactive, fill);
            } else if let Some(master) = self
                .studio
                .master_preview
                .as_mut()
                .filter(|p| p.has_pane(id))
            {
                master.note_preview(canvas, pixels_per_point, aspect);
                rendered = master.preview(&mut child, canvas, id, interactive, fill);
            } else if let Some(preview) = self.studio.pane_previews.get_mut(&source) {
                preview.note_preview(canvas, pixels_per_point, aspect);
                rendered = preview.preview(&mut child, canvas, id, interactive, fill);
            }
            if !rendered {
                self.panes[source].draw(&mut child, canvas, frame, &self.automatic_theme, live);
            }
        }
        child.data_mut(|d| {
            d.remove::<bool>(presentation_id);
            if let Some(previous) = previous_presentation {
                d.insert_temp(presentation_id, previous);
            }
            d.remove::<bool>(background_id);
            if let Some(previous) = previous_background {
                d.insert_temp(background_id, previous);
            }
        });
        // Paint and register the header after the canvas: it floats above both CPU
        // geometry and GPU callbacks, and its buttons/grip win pointer hit tests.
        let mut header_ui = child.new_child(
            egui::UiBuilder::new()
                .id_salt("header")
                .max_rect(rect.shrink(8.0)),
        );
        let header_visible = !presentation
            && (!self.appearance.pane_headers_on_hover
                || (ui.input(|input| input.pointer.hover_pos().is_some())
                    && ui.rect_contains_pointer(rect))
                || ui.input(|input| {
                    input.pointer.any_down()
                        && input
                            .pointer
                            .press_origin()
                            .is_some_and(|pos| rect.contains(pos))
                })
                || egui::Popup::is_id_open(ui.ctx(), child.id().with("pane-content"))
                || egui::DragAndDrop::payload::<DragPayload>(ui.ctx()).is_some_and(
                    |payload| matches!(*payload, DragPayload::Pane(source) if source == index),
                ));
        let mut next_content = None;
        let picker_id = child.id().with("pane-content");
        let header = header_visible.then(|| header_ui.horizontal(|ui| {
            if self.panel_fullscreen.is_none() && rect.width() >= 190.0 { workspace_ui::drag_grip(ui, index); }
            next_content = self.pane_content_picker(ui, index, picker_id);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let close = icons::sized_button(ui, Icon::Close, false, 24.0, if content == pane_menu::PaneContent::Visualizer(index) { "Close pane · Keep the instrument in Session." } else { "Restore the pane's original channel" });
                #[cfg(test)]
                ui.data_mut(|d| d.insert_temp(egui::Id::new(("close-pane", index)), close.rect));
                if close.clicked() {
                    if content == pane_menu::PaneContent::Visualizer(index) { self.pending_close = Some(index); }
                    else { next_content = Some(pane_menu::PaneContent::Visualizer(index)); }
                }
                let expanded = self.panel_fullscreen == Some(index);
                if icons::sized_button(ui, if expanded { Icon::Restore } else { Icon::Fullscreen }, false,
                    24.0, if expanded { "Exit panel fullscreen · Esc" } else { "Fullscreen panel · F" }).clicked() {
                    self.toggle_panel_fullscreen(index, Instant::now());
                }
                let frozen = self.panes[source].is_frozen();
                if rect.width() >= 250.0 && content != pane_menu::PaneContent::Master { ui.add_enabled_ui(live || frozen || self.panes[source].is_media(), |ui| {
                    if icons::sized_button(ui, if frozen { Icon::Play } else { Icon::Pause }, frozen, 24.0,
                        if frozen { "Resume this pane. Capture and other panes have kept running; paused time is omitted from this pane's history." }
                        else { "Freeze this pane for inspection. Audio capture and other panes keep running; settings remain editable." }).clicked() {
                        self.panes[source].toggle_freeze(frame, Instant::now());
                        self.selected_pane = source;
                    }
                }); }
            });
        }));
        if header.as_ref().is_some_and(|header| {
            ui.input(|input| {
                input.pointer.any_click()
                    && input
                        .pointer
                        .interact_pos()
                        .is_some_and(|pos| header.response.rect.contains(pos))
            }) && ui.rect_contains_pointer(header.response.rect)
        }) {
            self.pane_highlighted = true;
        }
        if !presentation && self.appearance.show_panel_gaps {
            paint_pane_frame(
                ui,
                rect,
                &self.theme,
                focus.has_focus()
                    || (self.pane_highlighted && self.selected_pane == index && source == index),
            );
        }
        if let Some(content) = next_content {
            self.apply_pane_content(index, content);
        }
        if content != pane_menu::PaneContent::Master {
            self.pane_context_menu(ui, index, rect, frame, live);
        }
        if let Some(started) = pane_started {
            self.performance.pane(
                format!("{} · {}", index + 1, self.panes[index].display_name()),
                started.elapsed(),
            );
        }
    }

    fn open_panes(&self) -> Vec<usize> {
        if let Some(i) = self.studio.solo_clip {
            return vec![i];
        }
        self.tiles.as_ref().map_or_else(Vec::new, Tile::ids)
    }

    // The full tree owns the instruments used by the mixer, recording and output.
    // Only the editor projects away hidden panes, preserving their split ratios.
    fn pane_hidden(&self, id: usize) -> bool {
        self.scenes.launcher.as_ref().is_some_and(|grid| {
            grid.tracks
                .iter()
                .any(|track| track.pane_hidden && track.pane == self.panes[id].instance_id())
        })
    }

    fn canvas_layout(&self) -> Option<Tile> {
        if let Some(i) = self.studio.solo_clip {
            return Some(Tile::Pane(i));
        }
        let tree = self.tiles.as_ref()?;
        if self
            .scenes
            .launcher
            .as_ref()
            .is_some_and(|g| g.tracks.iter().any(|t| t.pane_hidden))
        {
            tree.filtered(&|id| !self.pane_hidden(id))
        } else {
            Some(tree.clone())
        }
    }

    fn reveal_pane(&mut self, id: usize) {
        if let Some(grid) = &mut self.scenes.launcher
            && let Some(c) = grid.column(self.panes[id].instance_id())
        {
            grid.tracks[c].pane_hidden = false;
        }
        self.studio.pane_views.remove(&id);
        self.studio.master_view = false;
        self.studio.solo_clip = None;
    }

    fn close_pane(&mut self, id: usize) {
        if self.pane_content(id) != pane_menu::PaneContent::Visualizer(id) {
            self.apply_pane_content(id, pane_menu::PaneContent::Visualizer(id));
            return;
        }
        self.ensure_launcher();
        self.sync_playing_clips();
        let grid = self.scenes.launcher.as_mut().unwrap();
        let Some(c) = grid.column(self.panes[id].instance_id()) else {
            self.storage.notice = Some(
                "No free track to retain this instrument. Delete an unused track first.".into(),
            );
            return;
        };
        grid.tracks[c].pane_hidden = true;
        self.panel_fullscreen = None;
        self.studio.solo_clip = None;
        self.studio.pane_views.remove(&id);
        if self.selected_pane == id {
            self.pane_highlighted = false;
            self.inspecting_macro = None;
            if let Some(tree) = self.canvas_layout() {
                self.selected_pane = tree.ids()[0];
            }
        }
    }

    fn remove_instrument(&mut self, id: usize) {
        self.scenes.remote.retain(|a|!matches!(&a.target,crate::midi::remote::Target::Mix(Some(owner),_) if owner==self.panes[id].instance_id()));
        if let Some(grid) = self.scenes.launcher.as_mut()
            && let Some(column) = grid.column(self.panes[id].instance_id())
        {
            self.clear_track_clips(column);
            self.scenes.launcher.as_mut().unwrap().unlink(column);
            self.scene_library.focus = None;
            self.scene_library.reveal = None;
            self.studio.clips.invalidate = true;
        }
        self.studio.solo_clip = None;
        self.studio.pane_views.retain(|slot, content| {
            *slot != id && *content != pane_menu::PaneContent::Visualizer(id)
        });
        self.scene_macros
            .remove_component(self.panes[id].instance_id());
        self.panel_fullscreen = None;
        if let Some(tree) = self.tiles.take() {
            self.tiles = tree.remove(id);
        }
        self.panes[id].reset();
        if self.selected_pane == id {
            self.inspecting_macro = None;
        }
        self.studio.learn = None;
        self.panes[id].layer = None;
        self.panes[id].layer_image = None;
        self.panes[id].featured = false;
        if self.selected_pane == id {
            self.pane_highlighted = false;
        }
        if self.studio.fx_target == Some(id) {
            self.studio.fx_target = None;
            self.studio.inspecting_mix = false;
            self.studio.inspecting_scene = false;
        }
        if !self.open_panes().contains(&self.selected_pane) {
            self.selected_pane = self.open_panes().first().copied().unwrap_or(0);
        }
    }

    fn available_slot(&mut self, kind: ModuleKind) -> Option<usize> {
        let ids = self.tiles.as_ref().map_or_else(Vec::new, Tile::ids);
        let slot = (0..self.panes.len()).find(|id| !ids.contains(id));
        if let Some(id) = slot {
            self.scene_macros
                .remove_component(self.panes[id].instance_id());
            self.panes[id] = ModulePane::new_with_palette(kind, self.appearance.default_palette);
            Some(id)
        } else if self.panes.len() < MAX_PANES {
            self.panes.push(ModulePane::new_with_palette(
                kind,
                self.appearance.default_palette,
            ));
            Some(self.panes.len() - 1)
        } else {
            None
        }
    }

    fn add_component(&mut self, kind: ModuleKind, target: usize, edge: Edge) {
        self.studio.master_view = false;
        if !crate::visualizer_catalog::season::creatable(kind) {
            return;
        }
        if edge == Edge::Center && self.tiles.is_some() {
            self.panes[target].external.active = None;
            if self.panes[target].is_media()
                && !matches!(kind, ModuleKind::Image | ModuleKind::Video)
            {
                self.panes[target].audio_input = Default::default();
            }
            self.panes[target].kind = kind;
            if self.panes[target].is_media() {
                self.panes[target].audio_input = crate::signals::audio::Connection::Off;
            }
            self.panes[target].start_look(self.appearance.default_palette);
            self.scene_macros.ensure_instrument(&self.panes, target);
            self.panes[target].reset();
            self.selected_pane = target;
            self.pane_highlighted = true;
            return;
        }
        if self.open_panes().len() >= MAX_PANES {
            return;
        }
        if let Some(id) = self.available_slot(kind) {
            self.studio.solo_clip = None;
            if let Some(tree) = &mut self.tiles {
                if !tree.insert(target, id, edge) {
                    return;
                }
            } else {
                self.tiles = Some(Tile::Pane(id));
            }
            self.selected_pane = id;
            self.pane_highlighted = true;
            self.scene_macros.add_starters(&self.panes, id);
            if self.studio.session.mixer_visible()
                || self.panes.iter().any(|pane| pane.layer.is_some())
            {
                self.ensure_mix_layers();
                if let Some(layer) = &mut self.panes[id].layer {
                    layer.visible = true;
                }
            }
        }
    }

    fn add_media(&mut self, media: workspace_ui::MediaPayload, target: usize, edge: Edge) {
        use crate::media::files::import_image;
        if self.tiles.is_some() && edge != Edge::Center && self.open_panes().len() >= MAX_PANES {
            return;
        }
        let asset = match media {
            workspace_ui::MediaPayload::Disk(asset) => Ok(asset),
            workspace_ui::MediaPayload::Embedded(image) => import_image(&image),
        };
        let asset = match asset {
            Ok(asset) => asset,
            Err(error) => {
                self.storage.notice = Some(error);
                return;
            }
        };
        self.add_media_asset(asset, target, edge);
    }
    fn add_media_asset(&mut self, asset: crate::media::files::AssetRef, target: usize, edge: Edge) {
        use crate::media::files::Kind;
        let kind = match asset.kind {
            Kind::Image => ModuleKind::Image,
            Kind::Video => ModuleKind::Video,
            _ => return,
        };
        if !crate::visualizer_catalog::season::available(kind) {
            return;
        }
        if self.tiles.is_some() && edge != Edge::Center && self.open_panes().len() >= MAX_PANES {
            return;
        }
        self.begin_edit(true);
        self.add_component(kind, target, edge);
        let pane = &mut self.panes[self.selected_pane];
        if pane.kind == kind && pane.use_media(asset.clone()) {
            crate::media::remember_asset(&mut self.scenes.media, asset);
            self.ensure_mix_layers();
            if let Some(layer) = &mut self.panes[self.selected_pane].layer {
                layer.visible = true;
            }
            self.sidebar_open = true;
            self.inspecting_signal = false;
            self.inspecting_macro = None;
            self.studio.inspecting_mix = false;
            self.studio.inspecting_scene = false;
        }
        self.finish_edit();
    }
    fn apply_picked_media(&mut self, payload: workspace_ui::MediaPayload) {
        let Some(target) = self.media_browser.picking_for.take() else {
            return;
        };
        self.media_browser.picking_kind = None;
        let Some(index) = self
            .panes
            .iter()
            .position(|pane| pane.instance_id() == target)
        else {
            return;
        };
        // Existing image-material pickers keep their embedded PNG path; media
        // components use the original disk-backed file.
        self.begin_edit(true);
        if self.panes[index].is_media() {
            let asset = match payload {
                workspace_ui::MediaPayload::Disk(asset) => Ok(asset),
                workspace_ui::MediaPayload::Embedded(image) => {
                    crate::media::files::import_image(&image)
                }
            };
            match asset {
                Ok(asset) => {
                    self.panes[index].use_media(asset.clone());
                    crate::media::remember_asset(&mut self.scenes.media, asset);
                }
                Err(error) => self.storage.notice = Some(error),
            }
        } else {
            let image = match payload {
                workspace_ui::MediaPayload::Embedded(image) => Ok(image),
                workspace_ui::MediaPayload::Disk(asset) => {
                    crate::modules::ImageAsset::import(&asset.path())
                }
            };
            match image {
                Ok(image) => {
                    self.panes[index].use_image(image);
                }
                Err(error) => self.storage.notice = Some(error),
            }
        }
        self.finish_edit();
    }

    fn empty_canvas_drop(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let response = ui.interact(rect, ui.id().with("empty-drop"), Sense::hover());
        if let Some(payload) = response.dnd_hover_payload::<DragPayload>() {
            let label = match *payload {
                DragPayload::Mixer(Some(_)) => "Show channel here",
                DragPayload::Mixer(None) => "Show Master here",
                _ => "Add component",
            };
            workspace_ui::drop_hint(ui, rect, label, self.theme.accent);
        }
        if let Some(payload) = response.dnd_release_payload::<DragPayload>() {
            match payload.as_ref() {
                DragPayload::Mixer(Some(source)) if self.open_panes().contains(source) => {
                    self.reveal_pane(*source);
                    self.selected_pane = *source;
                    self.pane_highlighted = true;
                }
                DragPayload::Component(kind) => {
                    self.add_component(*kind, self.selected_pane, Edge::Right)
                }
                DragPayload::Preset(id) => self.place_preset(id, self.selected_pane, Edge::Right),
                DragPayload::Media(media) => {
                    self.add_media(media.clone(), self.selected_pane, Edge::Right)
                }
                _ => {}
            }
        }
    }

    fn dashboard(&mut self, ui: &mut egui::Ui, rect: Rect, frame: &AnalysisFrame) -> Option<Rect> {
        let Some(tree) = self.canvas_layout() else {
            // Passive guidance: the empty canvas must not behave like a giant
            // button or acquire a selection fill when the pointer crosses it.
            if self.appearance.show_panel_gaps {
                paint_pane_frame(ui, rect, &self.theme, false);
            }
            let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
            let message = painter.layout(
                if self.tiles.is_some() {
                    "Select a track in Session to reopen its pane, or drag a visualizer here."
                } else {
                    "Drag a visualizer or preset here from the browser."
                }
                .into(),
                FontId::proportional(14.0),
                self.theme.muted,
                (rect.width() - 48.0).clamp(1.0, 400.0),
            );
            let position = rect.center() - message.size() * 0.5;
            painter.galley(position, message, self.theme.muted);
            self.empty_canvas_drop(ui, rect);
            return None;
        };
        let show_gaps = self.appearance.show_panel_gaps;
        let (leaves, dividers) = tree.geometry_with_gaps(rect, show_gaps);
        if ui.input(|input| {
            input.pointer.any_click()
                && input.pointer.interact_pos().is_some_and(|pos| {
                    !leaves
                        .iter()
                        .any(|(id, cell)| *id == self.selected_pane && cell.contains(pos))
                })
        }) && ui.rect_contains_pointer(rect)
        {
            self.pane_highlighted = false;
        }
        let mut drop = None;
        for &(id, cell) in &leaves {
            self.pane(ui, id, cell, frame);
            let response = ui.interact(cell, ui.id().with(("pane-drop", id)), Sense::hover());
            if let Some(payload) = response.dnd_hover_payload::<DragPayload>()
                && let Some(pos) = ui.ctx().pointer_interact_pos()
            {
                let (edge, preview) = workspace::drop_zone(cell, pos);
                let can_drop = !matches!(*payload, DragPayload::Mixer(None))
                    && !matches!(*payload, DragPayload::Pane(source) if source == id)
                    && (edge == Edge::Center
                        || !matches!(
                            *payload,
                            DragPayload::Component(_)
                                | DragPayload::Preset(_)
                                | DragPayload::Media(_)
                        )
                        || self.open_panes().len() < MAX_PANES);
                if can_drop {
                    let message = match (payload.as_ref(), edge) {
                        (DragPayload::Pane(_), Edge::Center) => "Swap panes",
                        (
                            DragPayload::Component(_)
                            | DragPayload::Preset(_)
                            | DragPayload::Media(_),
                            Edge::Center,
                        ) => "Replace component",
                        (DragPayload::Mixer(Some(_)), Edge::Center) => "Show channel here",
                        (DragPayload::Mixer(Some(_)), _) => "Move channel here",
                        (DragPayload::Mixer(None), _) => "Show Master here",
                        _ => "Split here",
                    };
                    workspace_ui::drop_hint(ui, preview, message, self.theme.accent);
                }
            }
            if let Some(payload) = response.dnd_release_payload::<DragPayload>()
                && let Some(pos) = ui.ctx().pointer_interact_pos()
            {
                drop = Some((
                    payload.as_ref().clone(),
                    id,
                    workspace::drop_zone(cell, pos).0,
                ));
            }
        }
        let selected = leaves
            .iter()
            .find(|(id, _)| self.pane_highlighted && *id == self.selected_pane)
            .map(|(_, cell)| *cell);
        // Register resize targets last so touching panes cannot swallow edge gestures.
        for divider in dividers {
            let response = ui
                .interact(
                    divider.interaction_rect(),
                    ui.id().with(("tile-divider", &divider.path)),
                    Sense::click_and_drag(),
                )
                .on_hover_and_drag_cursor(if divider.axis == Axis::Horizontal {
                    egui::CursorIcon::ResizeHorizontal
                } else {
                    egui::CursorIcon::ResizeVertical
                })
                .help_text("Drag to resize adjacent panes. Double-click to make this split equal.");
            let value = if response.double_clicked() {
                Some(0.5)
            } else if response.dragged() {
                Some(divider.dragged_fraction(response.drag_delta()))
            } else {
                None
            };
            if let Some(value) = value {
                let visible = tree.ids();
                if let Some(layout) = &mut self.tiles {
                    layout.set_visible_fraction(&divider.path, value, &visible);
                }
            }
            if response.hovered() || response.dragged() {
                paint_resize_divider(ui, divider.handle, divider.axis, self.theme.accent);
            } else if !show_gaps {
                paint_pane_divider(ui, &divider, selected, &self.theme);
            }
        }
        if let Some((payload, target, edge)) = drop {
            match payload {
                DragPayload::Component(kind) => self.add_component(kind, target, edge),
                DragPayload::Preset(id) => self.place_preset(&id, target, edge),
                DragPayload::Media(media) => self.add_media(media, target, edge),
                DragPayload::Mixer(Some(source)) => {
                    if self.open_panes().contains(&source) {
                        if edge == Edge::Center {
                            self.apply_pane_content(
                                target,
                                pane_menu::PaneContent::Visualizer(source),
                            );
                        } else if let Some(tree) = &mut self.tiles
                            && (tree.move_pane(source, target, edge) || source == target)
                        {
                            self.reveal_pane(source);
                        }
                        self.selected_pane = source;
                        self.pane_highlighted = true;
                    }
                }
                DragPayload::Mixer(None) => {}
                DragPayload::Pane(source) => {
                    if let Some(tree) = &mut self.tiles
                        && tree.move_pane(source, target, edge)
                    {
                        self.selected_pane = source;
                        self.pane_highlighted = true;
                    }
                }
            }
        }
        if let Some(id) = self.pending_close.take() {
            self.close_pane(id);
        }
        selected
    }

    fn preset_content(&self, scope: Scope) -> Option<PresetContent> {
        let tree = self.tiles.as_ref()?;
        Some(match scope {
            Scope::Layout => PresetContent::Layout(tree.canonical()),
            Scope::View => {
                let panes: Vec<_> = tree
                    .ids()
                    .iter()
                    .map(|id| self.panes[*id].snapshot())
                    .collect();
                PresetContent::View {
                    background: self.background,
                    macros: Some(Box::new(self.scene_macros.for_panes(&panes))),
                    layout: tree.canonical(),
                    panes,
                }
            }
            Scope::Component => {
                PresetContent::Component(Box::new(self.panes[self.selected_pane].export_settings()))
            }
        })
    }

    fn bound_preset(&self, id: &str) -> Option<workspace::Preset> {
        let mut preset = self.storage.presets.iter().find(|p| p.id == id)?.clone();
        let signals = self.signal_ui.lock().unwrap_or_else(|e| e.into_inner());
        crate::project::bind_preset_inputs(
            &mut preset.content,
            &mut preset.signals,
            &preset.audio_inputs,
            &signals.bank,
        );
        crate::project::bind_preset_sources(&mut preset.content, &preset.signals, &signals.bank);
        Some(preset)
    }

    fn apply_preset(&mut self, id: &str) {
        let Some(mut preset) = self.bound_preset(id) else {
            return;
        };
        match &preset.content {
            PresetContent::Component(settings) => {
                let pane = &mut self.panes[self.selected_pane];
                if !preset.for_instrument(pane.kind, pane.external.active.as_deref()) {
                    return;
                }
                if pane.paste_settings(settings) {
                    if let Some(bank) = preset.performance.take() {
                        bank.apply(&mut self.scene_macros, pane);
                    }
                    pane.instrument_preset = Some(id.to_owned());
                    pane.reset();
                } else {
                    return;
                }
            }
            PresetContent::View {
                background,
                layout,
                panes,
                macros,
            } => {
                self.background = *background;
                self.scene_macros = macros
                    .clone()
                    .map(|m| *m)
                    .unwrap_or_else(|| crate::macros::scene::SceneMacros::from_legacy(panes, 0));
                self.panes = panes
                    .iter()
                    .map(|state| {
                        let mut pane = ModulePane::new(state.kind);
                        pane.restore(state);
                        pane
                    })
                    .collect();
                self.studio.solo_clip = None;
                self.tiles = Some(layout.clone());
                self.scene_macros.localize(&self.panes, &self.open_panes());
                self.selected_pane = 0;
            }
            PresetContent::Layout(layout) => {
                let old_len = self.panes.len();
                self.studio.solo_clip = None;
                self.tiles = Some(workspace::apply_layout(
                    &mut self.panes,
                    self.tiles.as_ref(),
                    layout,
                ));
                for i in old_len..self.panes.len() {
                    self.scene_macros.add_starters(&self.panes, i);
                }
                if !self.open_panes().contains(&self.selected_pane) {
                    self.selected_pane = self.open_panes()[0];
                }
            }
        }
        self.storage.active = preset.id;
        self.storage.modified = false;
    }

    fn manager_actions(&mut self, actions: Vec<workspace_ui::Action>) {
        for action in actions {
            match action {
                workspace_ui::Action::ExportInstrument(id) => self.share_instrument(Some(&id)),
                workspace_ui::Action::Apply(id) => self.apply_preset(&id),
                workspace_ui::Action::NewPresetPane(id) => {
                    self.place_preset(&id, self.selected_pane, Edge::Right)
                }
                workspace_ui::Action::ReplacePreset(id) => {
                    self.place_preset(&id, self.selected_pane, Edge::Center)
                }
                workspace_ui::Action::Tag(id, i) => self.storage.tag(&id, i),
                workspace_ui::Action::EditCollection(i, label) => {
                    self.storage.edit_collection(i, label)
                }
                workspace_ui::Action::PickMedia(media) => self.apply_picked_media(media),
                workspace_ui::Action::AddMedia(media) => {
                    self.add_media(media, self.selected_pane, Edge::Right)
                }
                workspace_ui::Action::Collect(asset) => {
                    if !self
                        .scenes
                        .media
                        .iter()
                        .any(|entry| matches!(entry,crate::media::Resource::Disk(a) if a==&asset))
                        && !crate::media::remember_asset(&mut self.scenes.media, asset)
                    {
                        self.storage.notice = Some("The project media library is full.".into());
                    }
                }
                workspace_ui::Action::Keep(asset) => self.storage.keep_media(asset),
                workspace_ui::Action::Add(kind) => {
                    self.add_component(kind, self.selected_pane, Edge::Right);
                    self.inspecting_signal = false;
                    self.inspecting_macro = None;
                }
                workspace_ui::Action::Save(name, scope, note) => {
                    if let Some(content) = self.preset_content(scope) {
                        let id = format!(
                            "user:{}",
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_nanos()
                        );
                        let signals = crate::project::dependencies(
                            &content,
                            &self
                                .signal_ui
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .bank,
                        );
                        let preset = workspace::Preset {
                            performance: (scope == Scope::Component
                                && self.panes[self.selected_pane].kind != ModuleKind::External)
                                .then(|| {
                                    workspace::Performance::capture(
                                        &self.scene_macros,
                                        &self.panes[self.selected_pane],
                                    )
                                }),
                            audio_inputs: self
                                .signal_ui
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .bank
                                .audio_inputs
                                .clone(),
                            signals,
                            id: id.clone(),
                            name,
                            note,
                            content,
                        };
                        match self.storage.insert_preset(preset) {
                            Ok(()) => {
                                if scope == Scope::Component {
                                    self.panes[self.selected_pane].instrument_preset = Some(id);
                                    self.manager
                                        .reveal_instrument(self.panes[self.selected_pane].kind);
                                }
                                self.manager.finish_save();
                            }
                            Err(error) => self.storage.notice = Some(error),
                        }
                    } else {
                        self.storage.notice =
                            Some("Add an instrument before saving a layout or full view.".into());
                    }
                }
                workspace_ui::Action::Rename(id, name, note) => {
                    if let Some(preset) = self
                        .storage
                        .presets
                        .iter_mut()
                        .find(|p| p.id == id && !p.factory())
                    {
                        preset.name = name;
                        preset.note = note;
                        self.storage.save_library();
                    }
                }
                workspace_ui::Action::Favorite(id) => self.storage.toggle_favorite(&id),
                workspace_ui::Action::Delete(id) => {
                    self.storage.favorites.remove(&id);
                    self.storage.browser.colors.remove(&id);
                    self.storage.presets.retain(|p| p.id != id || p.factory());
                    if self.storage.active == id {
                        self.storage.active = "custom".into();
                        self.storage.modified = false;
                    }
                    self.storage.save_library();
                }
            }
        }
    }

    fn workspace_view(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        snapshot: &AnalysisFrame,
        _now: Instant,
    ) {
        ui.data_mut(|data| {
            data.insert_temp(
                egui::Id::new(crate::media::PROJECT_SCOPE),
                self.media_browser.scope,
            )
        });
        self.publish_map(ui.ctx());
        self.poll_layer_image();
        if let Some(asset) = self.media_browser.poll_import(ui.ctx()) {
            self.storage.keep_media(asset);
        }
        for image in crate::media::take_imports(ui.ctx(), self.media_browser.scope) {
            crate::media::remember(&mut self.scenes.media, image);
        }
        if self
            .media_browser
            .picking_for
            .as_ref()
            .is_some_and(|target| !self.panes.iter().any(|pane| pane.instance_id() == target))
        {
            self.media_browser.picking_for = None;
        }
        if self.media_browser.picking_for.is_none() {
            self.media_browser.picking_kind = None;
        }
        self.media_browser
            .retain_uploads(&mut self.scenes.media, &self.panes);
        let open = self.open_panes();
        self.studio.pane_views.retain(|slot, content| {
            open.contains(slot)
                && match content {
                    pane_menu::PaneContent::Visualizer(source) => open.contains(source),
                    pane_menu::PaneContent::Master => true,
                }
        });
        let source_label = self
            .sources
            .iter()
            .find(|source| Some(source.node_name.as_str()) == self.selected_node.as_deref())
            .filter(|source| source.kind == SourceKind::Input)
            .map_or_else(
                || "System audio".to_owned(),
                |source| source.display_name.clone(),
            );
        #[cfg(feature = "development")]
        let source_label = if self.development.as_ref().is_some_and(|dev| dev.demo) {
            "Demo audio".into()
        } else {
            source_label
        };
        crate::signals::audio::set_default_source_label(ui.ctx(), source_label);
        if self.scenes.scenes.is_empty() {
            self.scenes.store(self.capture_scene());
        }
        ui.data_mut(|d| {
            for (i, pane) in self.panes.iter().enumerate() {
                let track = self
                    .scenes
                    .launcher
                    .as_ref()
                    .and_then(|grid| grid.tracks.iter().find(|t| t.pane == pane.instance_id()));
                let color = track.map_or_else(
                    || self.mixer_color(Some(i)),
                    |t| self.clip_track_color(t, Some(i)),
                );
                d.insert_temp(egui::Id::new(("macro-channel", pane.instance_id())), color);
            }
        });
        crate::macros::publish_mapping(
            ui.ctx(),
            self.macro_scope(),
            if self.studio.instrument_macros {
                self.scene_macros
                    .slots_for(&self.panes[self.selected_pane].target_context())
            } else {
                &self.scene_macros.project
            },
        );
        for pane in &mut self.panes {
            pane.set_scene_macros(&self.scene_macros);
        }
        if self.project_browser.open {
            self.project_browser_view(ui, rect, snapshot);
            return;
        }
        if self.scene_library.open {
            if let Some(command) = self.scene_library.show(ui, rect, &self.scenes) {
                self.scene_library_command(command);
            }
            return;
        }
        // This background response only receives clicks that no control owns.
        // Register it first so inspector fields, menus and dock controls retain
        // their interactions and do not deselect the pane while being edited.
        if ui
            .interact(rect, ui.id().with("workspace-background"), Sense::click())
            .clicked()
        {
            self.pane_highlighted = false;
        }
        if let Some(index) = self.panel_fullscreen {
            let mut panel_rect = rect;
            if self.fullscreen_macros && self.scene_macros.open {
                let mut layout = WorkspaceLayout {
                    dashboard: rect,
                    sidebar: None,
                    help: None,
                };
                let bar_rect = resize_performance_dock(
                    ui,
                    &mut layout,
                    &mut self.dock_height,
                    DockKind::Macros,
                    &self.theme,
                    self.appearance.show_panel_gaps,
                );
                panel_rect = layout.dashboard;
                self.scene_macro_bar(ui, bar_rect);
            }
            self.scene_library.canvas = Some(panel_rect);
            self.pane(ui, index, panel_rect, snapshot);
            if let Some(id) = self.pending_close.take() {
                self.close_pane(id);
            }
        } else {
            self.normal_workspace(ui, rect, snapshot);
        }
        if !self.studio.session.open || self.panel_fullscreen.is_some() {
            self.scene_library.cancel_name_edit();
        }
        self.channel_rename_dialog(ui.ctx());
    }

    fn has_macro_target(&self) -> bool {
        self.tiles.is_some()
            && (!self.studio.instrument_macros
                || !self.studio.inspecting_mix
                || self.studio.fx_target.is_some())
    }

    fn scene_macro_bar(&mut self, ui: &mut egui::Ui, rect: Rect) {
        if !self.has_macro_target() {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                if self.tiles.is_none() {
                    "Add an instrument to use macros"
                } else {
                    "Select an instrument to edit its macros"
                },
                egui::FontId::proportional(13.),
                ui.visuals().weak_text_color(),
            );
            return;
        }
        ui.data_mut(|d| {
            let key = egui::Id::new(crate::macros::INSPECT_SELECTION);
            if let Some(index) = self.inspecting_macro.filter(|_| self.sidebar_open) {
                d.insert_temp(key, index);
            } else {
                d.remove::<usize>(key);
            }
        });
        let inset = workspace_ui::dock_inset(self.appearance.show_panel_gaps);
        ui.painter().rect_filled(
            rect.shrink2(Vec2::new(0., inset)),
            if inset > 0. { 7. } else { 0. },
            self.theme.navigation,
        );
        let mut rect = rect;
        let mut toolbar = ui.new_child(egui::UiBuilder::new().id_salt("macro-bank").max_rect(
            Rect::from_min_size(rect.min + Vec2::Y * inset, Vec2::new(rect.width(), 28.)),
        ));
        toolbar.set_clip_rect(toolbar.max_rect().intersect(ui.clip_rect()));
        toolbar.horizontal_centered(|ui| {
            ui.add_space(4.);
            ui.spacing_mut().item_spacing.x = 5.;
            let before = self.studio.instrument_macros;
            ui.selectable_value(&mut self.studio.instrument_macros, false, "Project")
                .on_hover_text("Map a knob to parameters across multiple visualizers.");
            ui.selectable_value(&mut self.studio.instrument_macros, true, "Instrument")
                .on_hover_text("Use the selected instrument’s own macros.");
            if before != self.studio.instrument_macros {
                self.inspecting_macro = None;
                ui.ctx().request_repaint();
            }
            if ui.available_width() > 130. {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(if self.studio.instrument_macros {
                            self.panes[self.selected_pane].display_name().into_owned()
                        } else {
                            "Drag a parameter label onto a knob or click Map parameter".into()
                        })
                        .size(11.)
                        .color(self.theme.muted),
                    )
                    .truncate(),
                );
            }
        });
        rect.min.y += 28.;
        let project = !self.studio.instrument_macros;
        self.scene_macros.bar(
            ui,
            rect,
            &self.theme,
            &format!("instrument-{:?}", self.macro_scope()),
            if project {
                &mut self.panes
            } else {
                std::slice::from_mut(&mut self.panes[self.selected_pane])
            },
            self.appearance.show_panel_gaps,
            project,
        );
        if let Some(index) =
            ui.data_mut(|d| d.remove_temp::<usize>(egui::Id::new(crate::macros::INSPECT_REQUEST)))
        {
            self.studio.output_panel = None;
            self.inspecting_macro = Some(index);
            self.studio.inspecting_mix = false;
            self.studio.inspecting_scene = false;
            self.inspecting_signal = false;
            self.sidebar_open = true;
            self.panel_fullscreen = None;
        }
        for pane in &mut self.panes {
            pane.set_scene_macros(&self.scene_macros);
        }
    }
    fn normal_workspace(&mut self, ui: &mut egui::Ui, rect: Rect, snapshot: &AnalysisFrame) {
        let show_gaps = self.appearance.show_panel_gaps;
        let navigation = Rect::from_min_max(
            rect.min,
            Pos2::new(rect.right(), rect.top() + workspace_ui::NAV_HEIGHT),
        );
        workspace_ui::navigation_surface(ui, navigation, &self.theme);
        let header = navigation.shrink(workspace_ui::NAV_PADDING);
        let left_width = if cfg!(target_os = "macos") {
            36.0
        } else {
            106.0
        };
        let left = Rect::from_min_max(
            header.min,
            Pos2::new(header.left() + left_width, header.bottom()),
        );
        let label_output = header.width() >= 840.;
        let right_width = if label_output { 118. } else { 72. };
        let right = Rect::from_min_max(
            Pos2::new(header.right() - right_width, header.top()),
            header.max,
        );
        #[cfg(not(target_os = "macos"))]
        let mut menu_action = None;
        let mut tabs = workspace_ui::navigation_region(ui, left, "main-navigation", &self.theme);
        tabs.horizontal_centered(|ui| {
            #[cfg(not(target_os = "macos"))]
            crate::dropdown::menu_button(ui, "Menu", |ui| {
                let ctx = ui.ctx().clone();
                menu_action =
                    crate::project_menu::show(ui, self.project_browser.recent_menu(), |action| {
                        self.menu_item_state(&ctx, action)
                    });
            });
            let toggle = icons::browser_toggle(
                ui,
                self.manager.library_open,
                workspace_ui::NAV_CONTROL_HEIGHT,
                if self.manager.library_open {
                    "Hide browser · Ctrl + B"
                } else {
                    "Show browser · Ctrl + B\nBrowse visualizers and project media."
                },
            );
            toggle.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    true,
                    "Toggle component browser",
                )
            });
            #[cfg(test)]
            ui.data_mut(|data| {
                data.insert_temp(egui::Id::new("test-component-browser-toggle"), toggle.rect);
            });
            if toggle.clicked() {
                self.manager.toggle_library(ui.ctx());
            }
        });
        #[cfg(not(target_os = "macos"))]
        if let Some(action) = menu_action {
            self.menu_action(ui.ctx(), action);
        }
        let mut signals_open = self
            .signal_ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .show_signals;
        signals_open &= !self.studio.session.open;
        let macros_open = !self.studio.session.open && !signals_open && self.scene_macros.open;
        if signals_open && self.tiles.is_none() {
            self.inspecting_signal = true;
            self.inspecting_macro = None;
        }
        self.transport_bar(
            ui,
            Rect::from_min_max(
                egui::pos2(left.right() + 5., left.top()),
                egui::pos2(right.left() - 6., right.bottom()),
            ),
            navigation.center().x,
            snapshot.sample_rate,
        );
        let mut nav = workspace_ui::navigation_region(ui, right, "navbar", &self.theme);
        nav.horizontal_centered(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let can_inspect = signals_open
                    || self.tiles.is_some()
                    || self.inspecting_macro.is_some()
                    || self.scene_inspected()
                    || self.studio.output_panel.is_some();
                ui.add_enabled_ui(can_inspect, |ui| {
                    let compact = self.manager.library_open && rect.width() < 856.;
                    let visible = self.sidebar_open && !compact && can_inspect;
                    let toggle = icons::sidebar_toggle(
                        ui,
                        visible,
                        workspace_ui::NAV_CONTROL_HEIGHT,
                        if visible {
                            "Hide properties · Ctrl + P"
                        } else {
                            "Show properties · Ctrl + P"
                        },
                    );
                    toggle.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            can_inspect,
                            "Toggle inspector",
                        )
                    });
                    if toggle.clicked() {
                        if compact {
                            self.manager.library_open = false;
                        }
                        self.sidebar_open = compact || !self.sidebar_open;
                    }
                });
                ui.add_space(10.);
                self.display_button(ui, label_output);
            });
        });
        self.scene_macros.open = macros_open;
        {
            let mut panel = self.signal_ui.lock().unwrap_or_else(|e| e.into_inner());
            panel.show_signals = signals_open;
            if std::mem::take(&mut panel.inspect_requested) {
                self.studio.output_panel = None;
                self.inspecting_signal = true;
                self.inspecting_macro = None;
                self.sidebar_open = true;
            }
        }
        if !signals_open {
            self.inspecting_signal = false;
        }
        // Preserve a usable canvas and footer when a narrow window cannot fit both drawers.
        if !self.manager.modal_open()
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F))
        {
            self.manager.search_library();
        }
        let inspector_open = self.sidebar_open
            && (!self.manager.library_open || rect.width() >= 856.)
            && (self.tiles.is_some()
                || self.studio.output_panel.is_some()
                || self.inspecting_signal
                || self.inspecting_macro.is_some()
                || self.scene_inspected());
        let footer = Rect::from_min_max(
            Pos2::new(rect.left(), rect.bottom() - crate::global_bar::HEIGHT),
            rect.max,
        );
        if !self.manager.library_open || self.manager.browser_tab != workspace_ui::BrowserTab::Media
        {
            self.media_browser.picking_for = None;
        }
        let browser_openness =
            drawer_openness(ui.ctx(), "component-browser", self.manager.library_open);
        let inspector_openness = drawer_openness(ui.ctx(), "inspector", inspector_open);
        let margin = workspace_margin(show_gaps);
        let gap = workspace_ui::dock_inset(show_gaps);
        let browser_bounds = Rect::from_min_max(
            navigation.left_bottom() + Vec2::splat(margin),
            footer.right_top() - Vec2::Y * gap,
        );
        let browser_width = egui::lerp(
            library_width(browser_bounds, false, self.library_width)
                ..=library_width(browser_bounds, true, self.library_width),
            inspector_openness,
        );
        if browser_openness > 0.0 {
            let width = browser_width;
            let library = Rect::from_min_max(
                browser_bounds.min,
                Pos2::new(browser_bounds.left() + width, browser_bounds.bottom()),
            )
            .translate(Vec2::new(-width * (1.0 - browser_openness), 0.0));
            let mut drawer = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("browser-drawer")
                    .max_rect(library),
            );
            drawer.set_clip_rect(library.intersect(browser_bounds).intersect(ui.clip_rect()));
            self.library_browser(&mut drawer, library);
            if show_gaps {
                paint_pane_frame(&drawer, library, &self.theme, false);
            }
        }
        let content_bounds = Rect::from_min_max(
            Pos2::new(
                browser_bounds.left() + (browser_width + gap) * browser_openness,
                rect.top() + workspace_ui::NAV_HEIGHT,
            ),
            rect.max,
        );
        ui.painter().rect_filled(footer, 0.0, self.theme.navigation);
        let mut footer_ui = ui.new_child(egui::UiBuilder::new().id_salt("footer").max_rect(footer));
        let source_label = if self.sources.iter().any(|source| {
            Some(source.node_name.as_str()) == self.selected_node.as_deref()
                && source.kind == SourceKind::Input
        }) {
            "Audio input"
        } else {
            "System audio"
        };
        #[cfg(feature = "development")]
        let source_label = if self.development.as_ref().is_some_and(|dev| dev.demo) {
            "Demo audio"
        } else {
            source_label
        };
        self.global_bar.show(
            &mut footer_ui,
            &mut self.help_open,
            &mut self.render_fps,
            BarInfo {
                frame: snapshot,
                status: &self.status,
                theme: &self.theme,
                fps: self.display_fps,
                source_label,
            },
        );
        let dock_rect = crate::global_bar::dock_bounds(footer);
        ui.painter().hline(
            footer.x_range(),
            footer.top() + 0.5,
            Stroke::new(1., self.theme.muted.gamma_multiply(0.18)),
        );
        let mut dock = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("footer-dock-toggles")
                .max_rect(dock_rect),
        );
        dock.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.visuals_mut().selection.stroke.color = self.theme.accent;
            ui.spacing_mut().item_spacing.x = 0.0;
            let tab_width = dock_rect.width() / 3.0;
            ui.visuals_mut().panel_fill = self.theme.navigation;
            if dock_toggle(
                ui,
                signals_open,
                "Signals",
                "Audio routing, responses, LFOs and MIDI · Ctrl + Shift + B",
                tab_width,
            )
            .clicked()
            {
                self.toggle_signals();
            }
            if dock_toggle(
                ui,
                self.studio.session.open,
                "Session",
                "Launch clips, mix visualizers and assign audio inputs",
                tab_width,
            )
            .clicked()
            {
                self.toggle_session();
            }
            if dock_toggle(
                ui,
                macros_open,
                "Macros",
                "Show / hide Macros · Ctrl + Shift + M",
                tab_width,
            )
            .clicked()
            {
                self.toggle_macros();
            }
        });
        signals_open = self
            .signal_ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .show_signals;
        let content = content_bounds;
        let mut layout = workspace_layout_animated(
            content,
            inspector_openness,
            self.help_open,
            self.sidebar_width,
            show_gaps,
        );
        let active_dock = if self.studio.session.open {
            Some(DockKind::Session)
        } else if signals_open {
            Some(DockKind::Signals)
        } else if self.scene_macros.open {
            Some(DockKind::Macros)
        } else {
            None
        };
        let dock = active_dock.map(|kind| {
            if matches!(kind, DockKind::Session) && !self.studio.session.scenes {
                let expanded = self.dock_height.min(max_dock_height(&layout));
                let height = self.studio.session.collapsed_height(show_gaps, expanded);
                return dock_performance(&mut layout, height, show_gaps);
            }
            resize_performance_dock(
                ui,
                &mut layout,
                &mut self.dock_height,
                kind,
                &self.theme,
                show_gaps,
            )
        });
        // An open dock draws its own inset. With the dock closed, line up the
        // canvas (or help panel) with the browser.
        if dock.is_none() {
            layout.dashboard.max.y -= gap;
            if let Some(help) = &mut layout.help {
                *help = help.translate(-Vec2::Y * gap);
            }
        }
        if let Some((kind, dock)) = active_dock.zip(dock) {
            match kind {
                DockKind::Session => self.session_dock(ui, dock),
                DockKind::Signals => self.signals_dock(ui, dock, snapshot),
                DockKind::Macros => self.scene_macro_bar(ui, dock),
            }
        }
        if let Some(sidebar_rect) = layout.sidebar {
            ui.painter()
                .rect_filled(sidebar_rect, 0.0, self.theme.navigation);
            ui.painter().hline(
                sidebar_rect.x_range(),
                sidebar_rect.top() + 0.5,
                Stroke::new(1.0, self.theme.foreground.gamma_multiply(0.14)),
            );
            let mut sidebar = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("sidebar")
                    .max_rect(sidebar_rect),
            );
            sidebar.set_clip_rect(sidebar_rect.intersect(ui.clip_rect()));
            if let Some(tab) = self.studio.output_panel {
                self.output_inspector(&mut sidebar, tab, snapshot);
            } else if self.scene_inspected() {
                self.scene_inspector(&mut sidebar);
            } else if let Some(index) = self.inspecting_macro {
                let action = self.scene_macros.inspector(
                    &mut sidebar,
                    index,
                    &self.theme,
                    if self.studio.instrument_macros {
                        std::slice::from_mut(&mut self.panes[self.selected_pane])
                    } else {
                        &mut self.panes
                    },
                    &self.signal_ui,
                    !self.studio.instrument_macros,
                );
                match action {
                    crate::macros::scene::InspectAction::Close => self.sidebar_open = false,
                    crate::macros::scene::InspectAction::Signal(id) => {
                        let mut panel = self.signal_ui.lock().unwrap_or_else(|e| e.into_inner());
                        panel.selected = Some(id);
                        panel.show_signals = true;
                        self.studio.session.open = false;
                        self.studio.output_panel = None;
                        self.scene_macros.open = false;
                        self.inspecting_macro = None;
                        self.inspecting_signal = true;
                    }
                    crate::macros::scene::InspectAction::None => {}
                }
                for pane in &mut self.panes {
                    pane.set_scene_macros(&self.scene_macros);
                }
            } else if self.inspecting_signal {
                self.signal_inspector(&mut sidebar, sidebar_rect, snapshot);
            } else if self.studio.inspecting_mix {
                self.mix_inspector(&mut sidebar);
            } else {
                self.sidebar(&mut sidebar, snapshot);
            }
        }
        let choose_image = ui
            .data_mut(|data| {
                data.remove_temp::<bool>(egui::Id::new(crate::media::CHOOSE_IMAGE_REQUEST))
            })
            .unwrap_or(false);
        let choose_media = ui
            .data_mut(|data| {
                data.remove_temp::<bool>(egui::Id::new(crate::media::CHOOSE_MEDIA_REQUEST))
            })
            .unwrap_or(false);
        if choose_image || choose_media {
            self.manager.show_media();
            self.manager.library_open = true;
            self.media_browser.picking_for =
                Some(self.panes[self.selected_pane].instance_id().to_owned());
            self.media_browser.picking_kind = Some(
                if choose_media && self.panes[self.selected_pane].kind == ModuleKind::Video {
                    crate::media::files::Kind::Video
                } else {
                    crate::media::files::Kind::Image
                },
            );
        }
        let scene_drop = self.scene_drop(ui, layout.dashboard);
        self.studio_canvas(ui, layout.dashboard, snapshot);
        if scene_drop {
            workspace_ui::drop_hint(ui, layout.dashboard, "Launch clip", self.theme.accent);
        }
        if let Some(help_rect) = layout.help {
            ui.painter().rect_filled(
                help_rect,
                if show_gaps { 7.0 } else { 0.0 },
                self.theme.panel,
            );
            help::draw(ui, help_rect, &mut self.help_open);
        }
        if !show_gaps {
            let canvas = layout.dashboard;
            let border = pane_border_color(&self.theme, false);
            // Paint after the drawer surfaces, including Search and the inspector tabs.
            let vertical = |top, bottom| {
                paint_resize_divider(
                    ui,
                    Rect::from_min_max(top, bottom),
                    Axis::Horizontal,
                    border,
                );
            };
            let top_edge = |panel: Rect| {
                paint_resize_divider(
                    ui,
                    Rect::from_min_max(panel.min, panel.right_top()),
                    Axis::Vertical,
                    border,
                );
            };
            if browser_openness > 0.0 {
                vertical(canvas.min, Pos2::new(canvas.left(), footer.top()));
            }
            if let Some(sidebar) = layout.sidebar {
                vertical(sidebar.min, sidebar.left_bottom());
            }
            if let Some(help) = layout.help {
                top_edge(help);
            }
            // Signals and populated macro racks already draw their own frame.
            if let Some(panel) = dock
                && (matches!(active_dock, Some(DockKind::Session))
                    || matches!(active_dock, Some(DockKind::Macros) if !self.has_macro_target()))
            {
                top_edge(panel);
                if layout.help.is_some() {
                    vertical(panel.min, panel.left_bottom());
                }
            }
        }
        // Shared edges overlap pane hitboxes in the gapless layout. Register the
        // drawer handles last so resizing still owns those narrow edge gestures.
        resize_settings(
            ui,
            content,
            inspector_open && inspector_openness == 1.0,
            self.help_open,
            &mut self.sidebar_width,
            show_gaps,
        );
        if self.manager.library_open && browser_openness == 1.0 {
            resize_library(
                ui,
                browser_bounds,
                inspector_open,
                &mut self.library_width,
                show_gaps,
            );
        }
        if self.show_inspector {
            egui::Window::new("FFT inspector / diagnostics")
                .open(&mut self.show_inspector)
                .default_width(540.0)
                .show(ui.ctx(), |ui| {
                    diagnostics(ui, snapshot);
                    raw_inspector(ui, snapshot, &self.theme);
                });
        }
        if self.show_issues {
            let details = format!(
                "Source: {}\nState: {}\nSample rate: {} Hz · channels: {} · FFT: {}\nDropped samples: {} · capture epoch: {}\nPane {} · paused: {}\n{:#?}",
                self.selected_node.as_deref().unwrap_or("None"),
                self.status.label(),
                snapshot.sample_rate,
                snapshot.channels,
                snapshot.fft_size,
                snapshot.dropped_samples,
                snapshot.capture_epoch,
                self.selected_pane + 1,
                self.panes[self.selected_pane].is_frozen(),
                self.panes[self.selected_pane].copy_settings()
            );
            crate::issues::show(ui.ctx(), &mut self.show_issues, &details);
        }
        crate::shortcuts::show(ui.ctx(), &mut self.show_shortcuts);
        if let Some(notice) = self.storage.notice.clone() {
            egui::Window::new("Workspace notice").show(ui.ctx(), |ui| {
                ui.label(notice);
                if ui.button("Dismiss").clicked() {
                    self.storage.notice = None;
                }
            });
        }
    }
}

impl eframe::App for SymphosApp {
    fn requires_ui_when_hidden(&self) -> bool {
        #[cfg(all(feature = "development", target_os = "macos"))]
        if self.reliability.is_some() {
            return true;
        }
        self.recording.busy()
    }
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        let pressed = input
            .events
            .iter()
            .any(|e| matches!(e, egui::Event::PointerButton { pressed: true, .. }));
        let activity = input.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::PointerButton { .. }
                    | egui::Event::Key { pressed: true, .. }
                    | egui::Event::Text(_)
                    | egui::Event::Paste(_)
                    | egui::Event::MouseWheel { .. }
            )
        }) || (ctx.input(|i| i.pointer.any_down()) && !input.events.is_empty());
        if activity {
            self.begin_edit(pressed);
        }
        while let Some(action) = crate::project_menu::take() {
            if !self.menu_item_state(ctx, action).enabled {
                continue;
            }
            if matches!(
                action,
                crate::project_menu::Action::Undo | crate::project_menu::Action::Redo
            ) {
                if crate::shortcuts::editing_text(ctx) {
                    action.append_text_events(&mut input.events);
                } else {
                    self.menu_action(ctx, action);
                }
            } else if ((self.focused_slot(ctx).is_some() || self.focused_row(ctx).is_some())
                && matches!(
                    action,
                    crate::project_menu::Action::Cut
                        | crate::project_menu::Action::Copy
                        | crate::project_menu::Action::Paste
                ))
                || !action.append_text_events(&mut input.events)
            {
                self.begin_edit(true);
                self.menu_action(ctx, action);
            }
        }
    }
    fn on_exit(&mut self) {
        self.power.update(false);
        if let Some(ctx) = self.context.clone() {
            self.finish_save(&ctx);
            let state = self.workspace(&ctx);
            self.storage.checkpoint(&state);
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.context = Some(ui.ctx().clone());
        if let Some(save) = &self.saving {
            if save.worker.is_finished() {
                self.finish_save(ui.ctx());
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(50));
            }
        }
        if crate::color_picker::begin_frame(ui.ctx()) {
            self.begin_edit(true);
        }
        if !crate::shortcuts::editing_text(ui.ctx()) && !self.workspace_menu_blocked(ui.ctx()) {
            if ui.input_mut(|i| {
                i.consume_key(
                    egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                    egui::Key::Z,
                )
            }) {
                self.undo_edit(true);
            } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) {
                self.undo_edit(false);
            }
        }
        crate::project_menu::install();
        #[cfg(feature = "development")]
        if let Some(dev) = &mut self.development {
            if let Some((theme, scale)) = dev.poll(ui.ctx()) {
                self.automatic_theme = theme;
                self.automatic_scale = scale;
            }
            if let Some(path) = dev.performance_capture.take() {
                self.performance.start_capture(path);
            }
            if std::mem::take(&mut dev.stop_performance_capture) {
                self.performance.stop_capture();
            }
        }
        self.refresh_theme(ui.ctx());
        self.apply_appearance(ui.ctx());
        ui.ctx().data_mut(|d| {
            d.insert_temp(
                egui::Id::new("visual-target-fps"),
                self.render_fps
                    .max(self.recording.target_fps())
                    .max(self.output.target_fps()),
            );
            d.insert_temp(
                egui::Id::new("component-color-theme"),
                self.automatic_theme.clone(),
            )
        });
        help::begin_frame(ui);
        self.process_audio_events();
        #[cfg(all(feature = "development", target_os = "macos"))]
        if let Some(mut reliability) = self.reliability.take() {
            reliability.tick(self, ui.ctx());
            self.reliability = Some(reliability);
        }
        crate::signals::audio::set_hardware_devices(ui.ctx(), self.engine.hardware_devices());
        let now = Instant::now();
        let elapsed = now
            .duration_since(self.last_frame)
            .as_secs_f32()
            .max(1.0e-4);
        self.last_frame = now;
        self.controller.poll();
        let active = self.tiles.is_some()
            && ui.input(|i| i.focused)
            && !self.workspace_menu_blocked(ui.ctx())
            && !self.scene_library.open
            && !crate::shortcuts::editing_text(ui.ctx())
            && !egui::Popup::is_any_open(ui.ctx());
        let target = self.panel_fullscreen.unwrap_or(self.selected_pane);
        self.controller
            .apply(active.then(|| &mut self.panes[target]), elapsed);
        self.performance.begin(Duration::from_secs_f32(elapsed));
        self.display_fps += (elapsed.recip() - self.display_fps) * 0.08;
        let captured = self.engine.analysis().snapshot.load_full();
        let mut snapshot = (*captured).clone();
        {
            let mut panel = self.signal_ui.lock().unwrap_or_else(|e| e.into_inner());
            for pane in &mut self.panes {
                pane.reconcile_signals(&panel.bank);
            }
            self.scene_macros.reconcile(&self.panes, &panel.bank);
            panel.consumers.clear();
            panel.audio_consumers.clear();
            for i in self.open_panes() {
                let pane = &self.panes[i];
                if let crate::signals::audio::Connection::Input(id) = pane.audio_input {
                    panel.audio_consumers.entry(id).or_default().push(format!(
                        "{} · Pane {}",
                        pane.display_name(),
                        i + 1
                    ));
                }
            }
            for (index, slot) in self.scene_macros.all_slots().enumerate() {
                let index = index % 12;
                let Some(id) = slot.signal else {
                    continue;
                };
                for (target, parameter, _) in slot.routes() {
                    panel.consumers.entry(id).or_default().push(format!(
                        "Macro {} · {} · {}",
                        index + 1,
                        self.panes
                            .iter()
                            .find(|p| p.instance_id() == target.pane)
                            .map_or_else(|| target.kind.label().into(), ModulePane::display_name),
                        parameter.label
                    ));
                }
            }
            for (i, pane) in self.panes.iter().enumerate() {
                let mut settings = pane.copy_settings();
                if let Some(m) = settings.modulation_mut() {
                    for r in &m.routes {
                        if let Some(id) = r.signal {
                            panel.consumers.entry(id).or_default().push(format!(
                                "{} {} · {}",
                                pane.display_name(),
                                i + 1,
                                r.target.label()
                            ));
                        }
                    }
                }
            }
            if let Some(midi) = &self.midi_runtime {
                panel.midi_snapshot = midi.signals.load_full();
            }
            if let Some(runtime) = &self.signal_runtime {
                self.engine.sync_hardware(&panel.bank);
                runtime.bind_audio(self.engine.analysis().snapshot.clone());
                runtime.bind_hardware(self.engine.hardware_streams());
                runtime.publish(&panel.bank);
                runtime.connected.store(
                    matches!(self.status, AudioStatus::Streaming)
                        && self.engine.analysis().is_current(&captured),
                    std::sync::atomic::Ordering::Relaxed,
                );
                panel.snapshot = runtime.snapshot.load_full();
                snapshot.signals = Some(panel.snapshot.clone());
            }
            panel.advance_learning();
        }
        ui.data_mut(|d| {
            d.insert_temp(
                egui::Id::new(crate::signals::ui::CONTEXT_KEY),
                self.signal_ui.clone(),
            )
        });
        #[cfg(not(target_os = "macos"))]
        {
            // Compute availability outside input_mut to avoid re-locking egui input.
            let available: std::collections::BTreeSet<_> = crate::project_menu::commands()
                .filter(|c| self.menu_item_state(ui.ctx(), c.action).enabled)
                .map(|c| c.action.code())
                .collect();
            if let Some(action) =
                crate::project_menu::take_shortcut(ui.ctx(), |a| available.contains(&a.code()))
            {
                self.menu_action(ui.ctx(), action);
            }
        }
        self.advance_transport(now);
        self.handle_shortcut(ui.ctx(), &snapshot, now);
        let rect = ui.available_rect_before_wrap();
        ui.painter().rect_filled(rect, 0.0, self.theme.background);
        // Keep all assigned panes ingesting capture during panel fullscreen.
        // The analysis-side archive catches up after window occlusion.
        let after = self
            .open_panes()
            .iter()
            .filter(|id| self.panes[**id].audio_input == crate::signals::audio::Connection::Main)
            .map(|id| self.panes[*id].last_capture)
            .min()
            .unwrap_or(u64::MAX);
        let captures = self
            .engine
            .analysis()
            .capture_history
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .since(after);
        for id in self.open_panes() {
            self.panes[id].ingest_input(&captures, &snapshot);
        }
        if let Some(midi) = self.midi_runtime.as_ref().map(|m| m.snapshot.load_full()) {
            self.remote_input(&midi);
            if self.studio.remote.active {
                self.studio.serial = Some(midi.serial);
                self.midi_controller.reset(&midi);
            } else {
                self.mixer_midi(&midi);
            }
        }
        self.pad_feedback();
        self.receive_scene_preview(ui.ctx());
        self.project_browser
            .receive_preview(ui.ctx(), &self.storage.dir);
        self.recording.poll();
        self.render_outputs(ui.ctx(), &snapshot);
        // Hidden editor textures must not accumulate updates while native
        // presentation is skipped. Capture and the selected offscreen render
        // continue independently; the editor catches up when it becomes visible.
        if ui.input(|i| {
            i.viewport().visible().unwrap_or(true) && !i.viewport().minimized.unwrap_or(false)
        }) {
            self.workspace_view(ui, rect, &snapshot, now);
            if self.studio.remote.active {
                self.accept_map_click(ui.ctx());
            }
        }
        self.process_macro_mapping(ui.ctx());
        self.output.show(ui.ctx());
        if let Some((target, _)) = self.studio.learn {
            let title = target
                .and_then(|i| self.panes.get(i))
                .map_or_else(|| "Master".into(), ModulePane::display_name);
            egui::Window::new("Learn mixer fader")
                .collapsible(false)
                .resizable(false)
                .show(ui.ctx(), |ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(22.), Sense::hover());
                        icons::paint(ui, rect, Icon::Controller, self.theme.accent);
                        ui.strong(title);
                    });
                    ui.label("Move an absolute CC fader on an enabled MIDI input.");
                    if ui.button("Cancel").clicked()
                        || ui.input(|i| i.key_pressed(egui::Key::Escape))
                    {
                        self.studio.learn = None;
                    }
                });
        }
        self.show_settings(ui.ctx(), &snapshot);
        self.signal_ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .show_processor(ui.ctx(), &snapshot);
        self.project_controls(ui.ctx());
        self.manager
            .external_id
            .clone_from(&self.panes[self.selected_pane].external.active);
        let actions =
            self.manager
                .dialogs(ui.ctx(), &self.storage, self.panes[self.selected_pane].kind);
        self.manager_actions(actions);
        if let Some(action) = self.scene_browser.dialogs(ui.ctx()) {
            self.pending_scene = Some(action);
        }
        if let Some(command) = self.scene_library.dialogs(ui.ctx()) {
            self.scene_library_command(command);
        }
        if let Some(action) = self.pending_scene.take() {
            self.scene_action(action);
        }

        if let Some((target, parameter, control)) = crate::controller::take_assignment(ui.ctx())
            && let Some(index) = self.panes.iter().position(|p| {
                p.instance_id() == target.pane
                    && p.kind == target.kind
                    && (p.kind != ModuleKind::External || p.external.active == target.external_id)
            })
        {
            self.begin_edit(true);
            let visualizer_id = self.panes[index].gamepad_visualizer_id().to_owned();
            let bindings = &mut self.panes[index].gamepad;
            bindings.retain(|b| {
                b.visualizer_id != visualizer_id
                    || (b.control != control && b.parameter.field != parameter.field)
            });
            if bindings.len() < 256 {
                bindings.push(crate::controller::Binding {
                    visualizer_id,
                    parameter,
                    control,
                });
            }
            self.finish_edit();
        }
        if self.tiles.is_some()
            && !self.studio.remote.active
            && let Some(snapshot) = self.midi_runtime.as_ref().map(|m| m.snapshot.load_full())
        {
            let binding_edit = self.midi_controller.pending_change(ui.ctx(), &snapshot);
            if binding_edit {
                self.begin_edit(true);
            }
            self.midi_controller.other_banks(
                &snapshot,
                &self.scene_macros,
                &mut self.panes,
                self.studio.instrument_macros.then_some(self.selected_pane),
            );
            let (midi, slots) = if self.studio.instrument_macros {
                self.scene_macros
                    .midi_and_slots(&self.panes[self.selected_pane].target_context())
            } else {
                (&mut self.scene_macros.midi, &mut *self.scene_macros.project)
            };
            if self
                .midi_controller
                .update(ui.ctx(), &snapshot, midi, slots, &mut self.panes)
            {
                self.finish_edit();
            }
        }
        self.performance.master = self
            .recording
            .source
            .is_none()
            .then(|| self.recording.preview_metrics())
            .flatten()
            .or_else(|| {
                self.studio
                    .master_preview
                    .as_ref()
                    .unwrap_or(&self.output)
                    .metrics()
            });
        self.performance.show(
            ui.ctx(),
            self.render_fps
                .max(self.recording.target_fps())
                .max(self.output.target_fps()),
        );
        #[cfg(feature = "development")]
        self.design_system.show(ui.ctx(), &self.theme);
        self.settle_edit(ui.ctx());
        self.storage.poll_checkpoint();
        if ui.ctx().input(|input| input.viewport().close_requested()) {
            let state = self.workspace(ui.ctx());
            self.storage.checkpoint(&state);
        } else if self.storage.save_due() {
            let state = self.workspace(ui.ctx());
            self.storage.checkpoint_async(state);
        }
        self.project_browser.refresh_if_due();
        crate::project_menu::update(self.project_browser.recent_menu(), |action| {
            self.menu_item_state(ui.ctx(), action)
        });
        // Display cadence is a local performance preference, independent of FFT cadence.
        let open_panes = self.open_panes();
        let paused = open_panes
            .iter()
            .filter(|i| self.panes[**i].is_frozen())
            .count();
        let playing = self.recording.active() || paused < open_panes.len();
        self.power.update(self.appearance.keep_awake && playing);
        self.performance.context = crate::performance::Context {
            target: self
                .render_fps
                .max(self.recording.target_fps())
                .max(self.output.target_fps()),
            capture_epoch: captured.capture_epoch,
            audio_sequence: captured.sequence,
            audio_rate: captured.sample_rate,
            audio_peak: captured.peak,
            dropped_samples: captured.dropped_samples,
            panes: open_panes.len(),
            signals: self
                .signal_ui
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .bank
                .channels
                .len(),
            paused,
            minimized: ui.input(|i| i.viewport().minimized.unwrap_or(false)),
        };
        self.performance.finish(now.elapsed());
        let delay = self.frame_pacer.delay(
            now,
            Instant::now(),
            self.render_fps
                .max(self.recording.target_fps())
                .max(self.output.target_fps()),
        );
        // egui subtracts predicted_dt internally. Compensate so a 60 FPS
        // target does not become an immediate repaint on a 120 Hz display.
        let predicted = Duration::from_secs_f32(ui.input(|i| i.predicted_dt).max(0.0));
        // A second, immediate audience viewport can make redraws return before
        // vsync. Request the next absolute deadline even at 120 Hz to avoid a
        // hundreds-of-frames-per-second editor busy loop during idle playback.
        ui.ctx().request_repaint_after(delay + predicted);
    }
}

fn equalize_splits(tree: &mut Tile) {
    if let Tile::Split {
        fraction,
        first,
        second,
        ..
    } = tree
    {
        *fraction = 0.5;
        equalize_splits(first);
        equalize_splits(second);
    }
}

#[cfg(all(test, feature = "development"))]
mod workspace_interaction_tests {
    use super::*;

    #[test]
    fn pane_background_covers_header_and_padding_without_restarting_the_gradient() {
        use crate::background::{Background, Mode};
        for mode in [Mode::Color, Mode::Linear, Mode::Radial] {
            let ctx = egui::Context::default();
            let mut app = app();
            app.background = Background {
                mode,
                start: [90, 110, 130],
                ..Default::default()
            };
            let rect = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(700.0, 500.0));
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0))),
                    ..Default::default()
                },
                |ui| {
                    app.pane(ui, 0, rect, &AnalysisFrame::default());
                    assert!(
                        !crate::background::pane_painted(ui),
                        "pane context must not leak to other rendering"
                    );
                },
            );
            let background = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Rect(r) if r.rect == rect && r.stroke == Stroke::NONE => Some(r),
                    _ => None,
                })
                .expect("background covers the complete pane, including the header and gutters");
            assert_eq!(background.corner_radius, egui::CornerRadius::same(7));
            if mode == Mode::Color {
                assert_eq!(background.fill, Color32::from_rgb(90, 110, 130));
            } else {
                let texture = background.fill_texture_id();
                let fills = output
                    .shapes
                    .iter()
                    .filter(|s| match &s.shape {
                        egui::Shape::Rect(r) => r.brush.is_some() && r.fill_texture_id() == texture,
                        egui::Shape::Mesh(m) => m.texture_id == texture,
                        _ => false,
                    })
                    .count();
                assert_eq!(
                    fills, 1,
                    "the inset canvas must not restart the pane gradient"
                );
            }
            // Exercise rounded textured-rectangle tessellation as well as its bounds.
            ctx.tessellate(std::mem::take(&mut output.shapes), output.pixels_per_point);
            output.textures_delta.clear();
        }
    }

    #[test]
    fn pane_visualization_extends_behind_the_header_and_controls_stay_above_it() {
        let ctx = egui::Context::default();
        let mut app = app();
        app.panes[0].kind = ModuleKind::Filament;
        let rect = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(700.0, 500.0));
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0))),
                ..Default::default()
            },
            |ui| app.pane(ui, 0, rect, &AnalysisFrame::default()),
        );
        output.textures_delta.clear();
        let canvas = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("test-pane-canvas", 0))))
            .unwrap();
        assert_eq!(canvas, rect);
        let title = output
            .shapes
            .iter()
            .position(|shape| {
                matches!(&shape.shape, egui::Shape::Text(t)
                if t.galley.job.text == "Filament")
            })
            .unwrap();
        let sculpture = output.shapes.iter().position(|shape| {
            matches!(&shape.shape, egui::Shape::Mesh(mesh) if !mesh.vertices.is_empty())
        }).unwrap();
        assert!(
            sculpture < title,
            "pane chrome must paint over the visualizer"
        );
        assert!(output.shapes[sculpture].clip_rect.contains_rect(canvas));
        if let egui::Shape::Text(t) = &output.shapes[title].shape {
            assert!(canvas.contains(t.pos), "the header must overlap the canvas");
        }
    }

    #[test]
    fn full_canvas_shaders_reach_pane_edges_in_both_gap_modes() {
        let ctx = egui::Context::default();
        ctx.data_mut(|d| {
            d.insert_temp(
                egui::Id::new("visual-output-format"),
                eframe::egui_wgpu::wgpu::TextureFormat::Rgba8Unorm,
            )
        });
        let mut app = app();
        app.panes[0].kind = ModuleKind::Tunnel;
        let rect = Rect::from_min_size(Pos2::new(20., 40.), Vec2::new(620., 440.));
        for gaps in [true, false] {
            app.appearance.show_panel_gaps = gaps;
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800., 600.))),
                    ..Default::default()
                },
                |ui| app.pane(ui, 0, rect, &AnalysisFrame::default()),
            );
            assert_eq!(
                ctx.data(|d| d.get_temp::<Rect>(egui::Id::new(("test-pane-canvas", 0)))),
                Some(rect)
            );
            assert!(out.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Callback(callback) if callback.rect == rect) && shape.clip_rect.contains_rect(rect)));
            assert_eq!(out.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Rect(r) if r.rect == rect && r.corner_radius == egui::CornerRadius::same(7) && r.stroke.width > 0.0)), gaps);
            out.textures_delta.clear();
        }
    }

    #[test]
    fn pane_title_picker_shows_existing_sources_and_master_without_changing_scene() {
        let mut app = app();
        let ctx = egui::Context::default();
        let now = Instant::now();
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
        let locate = |out: &egui::FullOutput, label: &str| {
            out.shapes
                .iter()
                .rev()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(t) if t.galley.job.text == label => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label}"))
        };
        workspace_frame(&mut app, &ctx, now, vec![]);
        workspace_frame(&mut app, &ctx, now, vec![]);
        let title = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("pane-content-picker", 0))))
            .unwrap();
        let layout = app.tiles.clone();
        let original = app.panes[0].kind;
        let content = |app: &SymphosApp| app.pane_content(0);
        let out = click(&mut app, title.center());
        assert!(!out.shapes.iter().any(|shape| matches!(&shape.shape,
            egui::Shape::Text(t) if ["Visualizer", "Audio source", "Swap with pane"].contains(&t.galley.job.text.as_str())
        )));
        let target = format!("2 · {}", app.panes[1].display_name());
        click(&mut app, locate(&out, &target));
        assert_eq!(content(&app), pane_menu::PaneContent::Visualizer(1));
        assert_eq!(app.panes[0].kind, original);
        assert_eq!(app.tiles, layout);
        let center = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("pane-content-picker", 0))))
            .unwrap()
            .center();
        let out = click(&mut app, center);
        click(&mut app, locate(&out, "Master"));
        assert_eq!(content(&app), pane_menu::PaneContent::Master);
        assert_eq!(app.tiles, layout);
        app.apply_pane_content(0, pane_menu::PaneContent::Visualizer(1));
        app.remove_instrument(1);
        assert_eq!(content(&app), pane_menu::PaneContent::Visualizer(0));
    }

    #[test]
    fn hover_headers_follow_the_pointer_and_keep_the_source_visible_during_a_drag() {
        use crate::project_menu::Action;
        let ctx = egui::Context::default();
        let mut app = app();
        app.appearance.pane_headers_on_hover = true;
        app.panes[0].kind = ModuleKind::Filament;
        app.panes[1].kind = ModuleKind::Veroni;
        let left = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(400.0, 500.0));
        let right = left.translate(Vec2::new(420.0, 0.0));
        let draw = |app: &mut SymphosApp, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    app.pane(ui, 0, left, &AnalysisFrame::default());
                    app.pane(ui, 1, right, &AnalysisFrame::default());
                },
            );
            output.textures_delta.clear();
            assert_eq!(
                ctx.data(|d| d.get_temp::<Rect>(egui::Id::new(("test-pane-canvas", 0)))),
                Some(left),
                "hovering must not resize the visualizer"
            );
            output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(text)
                        if ["Filament", "Veroni"].contains(&text.galley.job.text.as_str()) =>
                    {
                        Some(text.galley.job.text.clone())
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert!(draw(&mut app, vec![]).is_empty());
        assert_eq!(
            draw(&mut app, vec![egui::Event::PointerMoved(left.center())]),
            ["Filament"]
        );
        assert_eq!(
            draw(&mut app, vec![egui::Event::PointerMoved(right.center())]),
            ["Veroni"]
        );
        assert!(draw(&mut app, vec![egui::Event::PointerGone]).is_empty());

        assert!(
            app.menu_item_state(&ctx, Action::PaneHeadersOnHover)
                .checked
        );
        app.menu_action(&ctx, Action::PaneHeadersOnHover);
        assert!(
            !app.menu_item_state(&ctx, Action::PaneHeadersOnHover)
                .checked
        );
        assert_eq!(draw(&mut app, vec![]), ["Filament", "Veroni"]);
        app.menu_action(&ctx, Action::PaneHeadersOnHover);

        let grip = left.min + Vec2::new(17.0, 20.0);
        draw(&mut app, vec![egui::Event::PointerMoved(grip)]);
        draw(&mut app, vec![button(grip, true)]);
        assert_eq!(
            draw(&mut app, vec![egui::Event::PointerMoved(right.center())]),
            ["Filament", "Veroni"]
        );
        assert!(egui::DragAndDrop::has_payload_of_type::<DragPayload>(&ctx));
        draw(&mut app, vec![button(right.center(), false)]);
        assert_eq!(draw(&mut app, vec![]), ["Veroni"]);
    }

    #[test]
    fn scene_background_survives_switching_undo_and_full_view_presets() {
        use crate::background::{Background, Mode};
        let mut app = app();
        app.scenes = crate::scenes::Book::new(app.capture_scene());
        let background = Background {
            mode: Mode::Linear,
            start: [12, 34, 56],
            end: [100, 30, 70],
            angle: 45.0,
            alpha: [255; 2],
        };
        app.begin_edit(true);
        app.background = background;
        app.finish_edit();
        app.undo_edit(false);
        assert!(app.background.is_default());
        app.undo_edit(true);
        assert_eq!(app.background, background);
        let view = app.preset_content(Scope::View).unwrap();
        assert!(app.workspace(&egui::Context::default()).matches(&view));
        app.scene_action(crate::scenes::Action::New);
        assert!(app.background.is_default());
        app.scene_action(crate::scenes::Action::Switch(1));
        assert_eq!(app.background, background);
        let state = app.capture_scene();
        app.background = Default::default();
        assert!(!app.workspace(&egui::Context::default()).matches(&view));
        app.apply_scene(state);
        assert_eq!(app.background, background);
    }

    fn app() -> SymphosApp {
        SymphosApp {
            midi_runtime: None,
            controller: Default::default(),
            midi_controller: Default::default(),
            signal_runtime: None,
            signal_ui: Default::default(),
            scene_macros: Default::default(),
            project_dialog: Default::default(),
            project_browser: Default::default(),
            recovered_workspace: false,
            scenes: Default::default(),
            saved_project: None,
            saving: None,
            background: Default::default(),
            history: Default::default(),
            performance: Default::default(),
            power: Default::default(),
            frame_pacer: Default::default(),
            recording: Default::default(),
            output: Default::default(),
            #[cfg(feature = "development")]
            design_system: Default::default(),
            scene_browser: Default::default(),
            media_browser: Default::default(),
            scene_library: Default::default(),
            pending_scene: None,
            engine: AudioEngine::development_mode(true),
            development: None,
            sources: Vec::new(),
            selected_node: None,
            source_manually_selected: false,
            status: AudioStatus::Idle,
            theme: AppTheme::default(),
            automatic_theme: AppTheme::default(),
            automatic_scale: 1.0,
            appearance: AppearancePreferences {
                pane_headers_on_hover: false,
                ..Default::default()
            },
            pending_zoom: None,
            settings_window: settings::SettingsWindow::default(),
            last_theme_check: Instant::now(),
            fullscreen: false,
            panel_fullscreen: None,
            fullscreen_macros: false,
            show_inspector: false,
            show_issues: false,
            show_shortcuts: false,
            settings_clipboard: None,
            pane_clipboard: None,
            display_fps: 0.0,
            render_fps: 60,
            last_frame: Instant::now(),
            panes: [
                ModuleKind::Waterfall,
                ModuleKind::Spectrum,
                ModuleKind::Waveform,
                ModuleKind::Spectrogram,
            ]
            .into_iter()
            .map(ModulePane::new)
            .collect(),
            tiles: Some(Tile::default_view()),
            storage: Storage::new(std::env::temp_dir().join("symphos-interaction-test-unused")),
            manager: Manager::default(),
            context: None,
            pending_close: None,
            selected_pane: 0,
            pane_highlighted: true,
            sidebar_open: false,
            sidebar_width: 236.0,
            library_width: workspace_ui::LIBRARY_WIDTH,
            dock_height: workspace::default_macros_height(),
            inspecting_signal: false,
            inspecting_macro: None,
            help_open: false,
            studio: Default::default(),
            #[cfg(all(feature = "development", target_os = "macos"))]
            reliability: None,
            global_bar: GlobalBar::default(),
        }
    }
    #[test]
    fn undo_redo_restores_components_signals_and_keeps_audio_runtime() {
        let mut app = app();
        app.scenes = crate::scenes::Book::new(app.capture_scene());
        let audio = app.engine.analysis().snapshot.clone();
        let id = app.panes[0].instance_id().to_owned();
        app.begin_edit(true);
        app.signal_ui
            .lock()
            .unwrap()
            .bank
            .add(crate::signals::Method::Lfo)
            .unwrap();
        app.remove_instrument(0);
        app.finish_edit();
        assert!(!app.open_panes().contains(&0));
        app.undo_edit(false);
        assert!(app.open_panes().contains(&0));
        assert_eq!(app.panes[0].instance_id(), id);
        assert!(app.signal_ui.lock().unwrap().bank.channels.is_empty());
        assert!(std::sync::Arc::ptr_eq(
            &audio,
            &app.engine.analysis().snapshot
        ));
        app.undo_edit(true);
        assert!(!app.open_panes().contains(&0));
        assert_eq!(app.signal_ui.lock().unwrap().bank.channels.len(), 1);
    }

    #[test]
    fn main_audio_inspection_never_creates_a_scene_channel() {
        let mut app = app();
        let ctx = egui::Context::default();
        app.panes[0].audio_input = crate::signals::audio::Connection::Main;
        let bank = app.signal_ui.lock().unwrap().bank.clone();
        app.inspect_audio_signal(0);
        assert_eq!(
            app.signal_ui.lock().unwrap().selected,
            Some(crate::signals::ui::MASTER_ID)
        );
        assert!(app.inspecting_signal && app.sidebar_open);
        let now = Instant::now();
        workspace_frame(&mut app, &ctx, now, vec![]);
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        assert!(out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == "Default audio input")));
        assert_eq!(app.signal_ui.lock().unwrap().bank, bank);
        app.sources = vec![crate::audio::AudioSource {
            global_id: 42,
            node_name: "test-input".into(),
            display_name: "Studio input".into(),
            kind: SourceKind::Input,
        }];
        app.selected_node = Some("test-input".into());
        workspace_frame(&mut app, &ctx, now, vec![]);
        assert_eq!(
            crate::signals::audio::default_source_label(&ctx),
            "Studio input"
        );
    }

    #[test]
    fn audio_shortcut_selects_the_signal_channel_without_a_separate_sketch_inspector() {
        let mut app = app();
        let ctx = egui::Context::default();
        let now = Instant::now();
        app.inspect_audio_signal(0);
        assert!(app.signal_ui.lock().unwrap().bank.audio_inputs.is_empty());
        let audio = app
            .signal_ui
            .lock()
            .unwrap()
            .bank
            .add_audio_input()
            .unwrap();
        app.panes[0].audio_input = crate::signals::audio::Connection::Input(audio);
        app.inspect_audio_signal(0);
        assert_eq!(app.signal_ui.lock().unwrap().selected, Some(audio));
        assert!(app.inspecting_signal && app.sidebar_open);
        workspace_frame(&mut app, &ctx, now, vec![]);
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        let contains = |name: &str| {
            out.shapes
                .iter()
                .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == name))
        };
        assert!(contains("Audio input") && contains("Connected sketches"));
        assert!(!contains("Sketch audio connection") && !contains("Audio & modulation…"));
        assert!(!contains("Audio inputs") && !contains("Sketch connections"));
        assert_eq!(app.signal_ui.lock().unwrap().bank.audio_inputs.len(), 1);
    }

    #[test]
    fn waterfall_camera_gestures_work_without_switching_away_from_signal_inspector() {
        for expanded_response in [false, true] {
            let mut app = app();
            app.tiles = Some(Tile::Pane(0));
            let audio = app
                .signal_ui
                .lock()
                .unwrap()
                .bank
                .add_audio_input()
                .unwrap();
            app.panes[0].audio_input = crate::signals::audio::Connection::Input(audio);
            app.inspect_audio_signal(0);
            let ctx = egui::Context::default();
            let now = Instant::now();
            workspace_frame(&mut app, &ctx, now, vec![]);
            let out = workspace_frame(&mut app, &ctx, now, vec![]);
            if expanded_response {
                let pos = out
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if t.galley.job.text == "Sketch response" => {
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
                let out = scroll_workspace_inspector(&mut app, &ctx, now, 144.0);
                assert!(out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == "Frequency Range")));
            }
            let camera = |app: &SymphosApp| {
                let settings = serde_json::to_value(app.panes[0].copy_settings()).unwrap();
                (
                    settings["Waterfall"]["yaw"].clone(),
                    settings["Waterfall"]["elevation"].clone(),
                )
            };
            let initial = camera(&app);
            let start = Pos2::new(200.0, 180.0);
            let end = start + Vec2::new(40.0, 30.0);
            workspace_frame(&mut app, &ctx, now, vec![egui::Event::PointerMoved(start)]);
            workspace_frame(&mut app, &ctx, now, vec![button(start, true)]);
            workspace_frame(&mut app, &ctx, now, vec![egui::Event::PointerMoved(end)]);
            workspace_frame(&mut app, &ctx, now, vec![button(end, false)]);
            assert_ne!(initial, camera(&app));
            assert!(
                app.inspecting_signal,
                "camera drags must retain the Signals inspector"
            );
            assert_eq!(app.signal_ui.lock().unwrap().selected, Some(audio));
            // Double-click resets; a subsequent click-hold-drag still rotates.
            for _ in 0..40 {
                workspace_frame(&mut app, &ctx, now, vec![]);
            }
            for _ in 0..2 {
                workspace_frame(
                    &mut app,
                    &ctx,
                    now,
                    vec![egui::Event::PointerMoved(start), button(start, true)],
                );
                workspace_frame(&mut app, &ctx, now, vec![button(start, false)]);
            }
            assert_eq!(initial, camera(&app));
            workspace_frame(&mut app, &ctx, now, vec![button(start, true)]);
            workspace_frame(&mut app, &ctx, now, vec![egui::Event::PointerMoved(end)]);
            workspace_frame(&mut app, &ctx, now, vec![button(end, false)]);
            assert_ne!(initial, camera(&app));
        }
    }

    #[test]
    fn undo_scene_creation_and_grouped_parameter_drag() {
        let mut app = app();
        app.scenes = crate::scenes::Book::new(app.capture_scene());
        let original = app.scenes.active_scene;
        app.begin_edit(true);
        app.scene_action(crate::scenes::Action::Duplicate);
        app.finish_edit();
        assert_eq!(app.scenes.scenes.len(), 2);
        app.undo_edit(false);
        assert_eq!(app.scenes.scenes.len(), 1);
        assert_eq!(app.scenes.active_scene, original);
        app.undo_edit(true);
        assert_eq!(app.scenes.scenes.len(), 2);
        app.begin_edit(true);
        for value in [0.2, 0.4, 0.6] {
            app.begin_edit(false);
            let mut settings = app.panes[0].copy_settings();
            crate::macros::set_many(&mut settings, &[("height".into(), value)]);
            app.panes[0].paste_settings(&settings);
        }
        app.finish_edit();
        app.undo_edit(false);
        assert_eq!(
            crate::macros::get(&app.panes[0].copy_settings(), "height"),
            Some(f64::from(0.85_f32))
        );
        app.undo_edit(true);
        assert_eq!(
            crate::macros::get(&app.panes[0].copy_settings(), "height"),
            Some(f64::from(0.6_f32))
        );
    }

    #[test]
    fn library_refresh_and_inspector_navigation_do_not_consume_parameter_undo() {
        let mut app = app();
        app.scenes = crate::scenes::Book::new(app.capture_scene());
        app.begin_edit(true);
        let mut settings = app.panes[0].copy_settings();
        crate::macros::set_many(&mut settings, &[("height".into(), 1.2)]);
        app.panes[0].paste_settings(&settings);
        app.finish_edit();

        app.begin_edit(true);
        app.selected_pane = 1;
        app.scene_macros.open = false;
        app.scene_action(crate::scenes::Action::Library);
        app.finish_edit();

        // One Undo reaches the actual parameter edit, not the Library's book cache.
        app.undo_edit(false);
        assert_eq!(
            crate::macros::get(&app.panes[0].copy_settings(), "height"),
            Some(f64::from(0.85_f32))
        );
        assert_eq!(app.selected_pane, 1);
        assert!(!app.scene_macros.open);
        assert!(!app.history.can_undo());
        app.undo_edit(true);
        assert_eq!(
            crate::macros::get(&app.panes[0].copy_settings(), "height"),
            Some(f64::from(1.2_f32))
        );
    }

    #[test]
    fn automatic_camera_motion_does_not_make_edits_or_jump_on_parameter_undo() {
        let mut app = app();
        let mut settings = serde_json::to_value(app.panes[0].copy_settings()).unwrap();
        settings["Waterfall"]["auto_orbit"] = true.into();
        settings["Waterfall"]["motion"] = serde_json::json!({"axis":"Time", "wobble":true});
        app.panes[0].paste_settings(&serde_json::from_value(settings).unwrap());
        app.scenes = crate::scenes::Book::new(app.capture_scene());
        let now = Instant::now();
        let initial = app.panes[0].advance_waterfall_camera(now);
        app.begin_edit(true);
        let mut settings = app.panes[0].copy_settings();
        let animated = app.panes[0].advance_waterfall_camera(now + Duration::from_millis(100));
        assert_ne!(initial, animated);
        assert_eq!(app.panes[0].copy_settings(), settings);
        app.finish_edit();
        assert!(!app.history.can_undo());
        app.begin_edit(true);
        crate::macros::set_many(&mut settings, &[("height".into(), 1.4)]);
        app.panes[0].paste_settings(&settings);
        app.finish_edit();
        let before_undo = app.panes[0].advance_waterfall_camera(now + Duration::from_millis(200));
        app.undo_edit(false);
        let restored = app.panes[0].copy_settings();
        assert_eq!(
            app.panes[0].advance_waterfall_camera(now + Duration::from_millis(200)),
            before_undo
        );
        assert_eq!(
            crate::macros::get(&restored, "height"),
            Some(f64::from(0.85_f32))
        );
    }

    #[test]
    fn scenes_recall_both_tabs_keep_edits_and_do_not_restart_audio() {
        let mut app = app();
        let source = app.engine.analysis().snapshot.clone();
        app.scene_action(crate::scenes::Action::Rename(1, "Intro".into()));
        app.signal_ui
            .lock()
            .unwrap()
            .bank
            .add(crate::signals::Method::Lfo)
            .unwrap();
        app.signal_ui.lock().unwrap().show_signals = true;
        app.scene_action(crate::scenes::Action::Duplicate);
        let duplicate = app.scenes.active_scene;
        app.signal_ui.lock().unwrap().bank.channels[0].name = "Drop pulse".into();
        app.panes[0].kind = ModuleKind::Rings;
        app.scene_action(crate::scenes::Action::Switch(1));
        assert_eq!(app.panes[0].kind, ModuleKind::Waterfall);
        assert_ne!(
            app.signal_ui.lock().unwrap().bank.channels[0].name,
            "Drop pulse"
        );
        assert!(app.signal_ui.lock().unwrap().show_signals);
        app.scene_action(crate::scenes::Action::Switch(duplicate));
        assert_eq!(app.panes[0].kind, ModuleKind::Rings);
        assert_eq!(
            app.signal_ui.lock().unwrap().bank.channels[0].name,
            "Drop pulse"
        );
        assert!(std::sync::Arc::ptr_eq(
            &source,
            &app.engine.analysis().snapshot
        ));
        app.scene_action(crate::scenes::Action::New);
        assert!(app.signal_ui.lock().unwrap().bank.channels.is_empty());
        assert!(app.tiles.is_none());
        assert!(
            app.panes[0]
                .macros
                .banks
                .iter()
                .flatten()
                .all(|m| m.parameter.is_none() && m.signal.is_none())
        );
        let state = app.workspace(&egui::Context::default());
        let loaded = Session::decode(&serde_json::to_vec(&state).unwrap()).unwrap();
        assert_eq!(loaded.scenes.as_ref().unwrap().scenes.len(), 3);
        let project = crate::project::Project::capture(loaded);
        assert!(project.validate());
        assert_eq!(
            project.scenes.scenes[1].state.panes[0].kind,
            ModuleKind::Rings
        );
    }

    #[test]
    fn instruments_keep_independent_macros_and_recall_preserves_deliberate_edits() {
        use crate::scenes::Action;
        let mut app = app();
        app.scene_action(Action::New);
        app.add_component(ModuleKind::Filament, 0, Edge::Right);
        let first = app.panes[app.selected_pane].target_context();
        app.add_component(ModuleKind::Sphere, 0, Edge::Right);
        let second = app.panes[app.selected_pane].target_context();
        assert_eq!(
            app.scene_macros.slots_for(&first)[0].name.as_deref(),
            Some("Reach")
        );
        assert_eq!(
            app.scene_macros.slots_for(&second)[0].name.as_deref(),
            Some("Displacement")
        );
        app.scene_macros.slots_for_mut(&second)[3] = Default::default();
        app.add_component(ModuleKind::Tunnel, 0, Edge::Center);
        let third = app.panes[app.selected_pane].target_context();
        assert_eq!(
            app.scene_macros.slots_for(&third)[1].name.as_deref(),
            Some("Flight speed")
        );
        for target in [first, second, third] {
            assert!(
                app.scene_macros
                    .slots_for(&target)
                    .iter()
                    .flat_map(|s| s.routes())
                    .all(|(t, _, _)| *t == target)
            );
        }
        let before = app.scene_macros.clone();
        let id = app.scenes.active_scene;
        app.scene_action(Action::New);
        app.scene_action(Action::Switch(id));
        assert_eq!(app.scene_macros, before);
    }

    #[test]
    fn unknown_visualizer_survives_editor_save_and_install() {
        use crate::visualizer_catalog::contours;
        let dir =
            std::env::temp_dir().join(format!("symphos-unknown-editor-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let example =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/visualizers/tide-lace");
        let id = "org.example.tide-lace";
        let source = example.join("tide-lace.symphos.json");
        let pack = example.join("tide-lace.visualizer.json");
        let copy = dir.join("edited.symphos.json");
        let mut app = app();
        app.storage.dir = dir.clone();
        let ctx = egui::Context::default();
        app.open_project(&source);
        assert_eq!(app.panes[0].kind, ModuleKind::External);
        assert_eq!(app.panes[0].display_name(), id);
        let bindings = app.scene_macros.clone();
        let record = app.panes[0].external.active_record().unwrap().clone();
        assert!(record.package().is_none());
        app.add_component(ModuleKind::Oscilloscope, 0, Edge::Right);
        app.scene_action(crate::scenes::Action::Rename(1, "Second rehearsal".into()));
        app.save_project(&ctx, &copy);
        app.finish_save(&ctx);
        app.open_project(&copy);
        assert_eq!(app.scenes.current().unwrap().name, "Second rehearsal");
        assert_eq!(app.panes[1].kind, ModuleKind::Oscilloscope);
        let mut original = app.scene_macros.clone();
        assert_eq!(
            original
                .slots_for(&app.panes[1].target_context())
                .iter()
                .filter(|s| s.starter.is_some())
                .count(),
            6
        );
        original.remove_component(app.panes[1].instance_id());
        assert_eq!(original, bindings);
        assert_eq!(app.panes[0].external.active_record().unwrap(), &record);
        assert!(contours::install(&pack, &dir, Some((id, 2))).is_err());
        assert!(record.package().is_none());
        contours::install(&pack, &dir, Some((id, 1))).unwrap();
        assert_eq!(app.panes[0].display_name(), "Tide Lace");
        assert_eq!(
            crate::macros::get(&app.panes[0].copy_settings(), "fold"),
            Some(0.68)
        );
        let mut signals = crate::signals::Snapshot::default();
        signals.values.insert(
            1,
            crate::signals::Sample {
                value: 0.5,
                availability: 1.,
                ..Default::default()
            },
        );
        let target = bindings.slots[0].target.as_ref().unwrap();
        let values = crate::macros::scene::state_for(&bindings.slots, target).effective(
            target.kind,
            &app.panes[0].copy_settings(),
            Some(&signals),
        );
        assert_eq!(values[0].0, "fold");
        assert!((values[0].1 - 0.915).abs() < 1e-5);
        app.scene_macros.snapshots.recall(1, &mut app.panes);
        assert_eq!(
            crate::macros::get(&app.panes[0].copy_settings(), "fold"),
            Some(0.92)
        );
        app.save_project(&ctx, &copy);
        app.finish_save(&ctx);
        let doc: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&copy).unwrap()).unwrap();
        let pane = &doc["scenes"][0]["panes"][0];
        assert_eq!(pane["visualizer_id"], id);
        assert_eq!(pane["sections"][id], record.section);
        assert_eq!(pane["macros"]["banks"][id], *record.bank.as_ref().unwrap());
        let envelope = pane["settings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["visualizer_id"] == id)
            .unwrap();
        let mut expected = (*record.envelope).clone();
        expected["settings"]["fold"] = serde_json::json!(0.92);
        assert_eq!(*envelope, expected);
        assert_eq!(
            doc["scenes"][0]["macros"]["midi"][0]["target"]["visualizer_id"],
            id
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saving_project_includes_inactive_edits_and_reopening_preserves_preferences() {
        let mut app = app();
        let ctx = egui::Context::default();
        app.scene_action(crate::scenes::Action::Duplicate);
        app.panes[0].kind = ModuleKind::Cylinder;
        app.scene_action(crate::scenes::Action::Switch(1));
        let path =
            std::env::temp_dir().join(format!("symphos-scene-app-{}.json", std::process::id()));
        app.save_project(&ctx, &path);
        app.finish_save(&ctx);
        assert!(!app.project_changed(&ctx));
        let saved = crate::project::Project::open(&path).unwrap();
        assert_eq!(
            saved.scenes.scenes[1].state.panes[0].kind,
            ModuleKind::Cylinder
        );
        app.signal_ui
            .lock()
            .unwrap()
            .bank
            .add(crate::signals::Method::Band)
            .unwrap();
        assert!(app.project_changed(&ctx));
        let appearance = serde_json::to_value(&app.appearance).unwrap();
        app.selected_node = Some("test-device".into());
        app.open_project(&path);
        assert_eq!(serde_json::to_value(&app.appearance).unwrap(), appearance);
        assert_eq!(app.selected_node.as_deref(), Some("test-device"));
        assert_eq!(app.scenes.scenes.len(), 2);
        assert!(!app.project_changed(&ctx));
        app.new_project(&ctx);
        assert_eq!(app.scenes.scenes.len(), 1);
        assert!(app.project_dialog.current_path.is_none());
        assert!(app.signal_ui.lock().unwrap().bank.channels.is_empty());
        assert!(!app.project_changed(&ctx));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn project_browser_switching_preserves_unsaved_edits_and_factory_templates() {
        use crate::project::{Replacement, Template};
        let mut app = app();
        let ctx = egui::Context::default();
        let dir =
            std::env::temp_dir().join(format!("symphos-browser-switch-{}", std::process::id()));
        app.storage = Storage::new(dir.clone());
        app.new_project_from(&ctx, Template::Analyzer);
        assert_eq!(app.open_panes().len(), 4);
        assert_eq!(app.panes[0].kind, ModuleKind::Spectrum);
        assert!(!app.project_changed(&ctx));
        app.scenes.current_mut().unwrap().name = "My analyzer".into();
        app.request_project_replacement(&ctx, Replacement::New(Template::Factory(0)));
        assert!(app.project_dialog.pending.is_some());
        assert_eq!(app.scenes.current().unwrap().name, "My analyzer");
        app.project_dialog.pending = None;
        let path = dir.join("Show/Show.symphos.json");
        app.save_project(&ctx, &path);
        app.finish_save(&ctx);
        assert!(!app.project_changed(&ctx));
        app.scenes.current_mut().unwrap().name = "Updated".into();
        app.save_project(&ctx, &path);
        app.finish_save(&ctx);
        app.request_project_replacement(&ctx, Replacement::Previous(path.clone()));
        assert_eq!(app.scenes.current().unwrap().name, "My analyzer");
        assert!(app.project_changed(&ctx));
        assert!(app.project_dialog.current_path.is_none());
        assert!(app.project_dialog.path.contains("Recovered"));
        assert_eq!(
            crate::project::Project::open(&path)
                .unwrap()
                .scenes
                .current()
                .unwrap()
                .name,
            "Updated"
        );
        app.new_project_from(&ctx, Template::Factory(0));
        assert_eq!(
            app.scenes.current().unwrap().name,
            crate::scenes::packs::all()[0].name
        );
        assert!(app.scenes.current().unwrap().preview.is_some());
        assert!(!app.project_changed(&ctx));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn file_menu_recent_project_commands_share_safe_replacement_workflow() {
        use crate::project_menu::Action;
        let mut app = app();
        let ctx = egui::Context::default();
        let dir = std::env::temp_dir().join(format!("symphos-file-menu-{}", std::process::id()));
        app.storage = Storage::new(dir.clone());
        app.new_project(&ctx);
        let first = dir.join("First/First.symphos.json");
        app.save_project(&ctx, &first);
        app.finish_save(&ctx);
        app.new_project(&ctx);
        let second = dir.join("Second/Second.symphos.json");
        app.save_project(&ctx, &second);
        app.finish_save(&ctx);
        assert_eq!(app.project_browser.recent_menu()[0].title, "Second");
        assert!(app.menu_item_state(&ctx, Action::OpenRecent(1)).enabled);
        assert!(!app.menu_item_state(&ctx, Action::OpenRecent(2)).enabled);
        app.scenes.current_mut().unwrap().name = "Unsaved edit".into();
        app.menu_action(&ctx, Action::OpenRecent(1));
        assert_eq!(
            app.project_dialog.pending,
            Some(crate::project::Replacement::Open(
                first.canonicalize().unwrap()
            ))
        );
        assert_eq!(app.scenes.current().unwrap().name, "Unsaved edit");
        app.project_dialog.pending = None;
        app.save_project(&ctx, &second);
        app.finish_save(&ctx);
        app.menu_action(&ctx, Action::OpenRecent(1));
        assert_eq!(
            app.project_dialog.current_path,
            Some(first.canonicalize().unwrap())
        );
        app.menu_action(&ctx, Action::ClearRecent);
        assert!(!app.menu_item_state(&ctx, Action::OpenRecent(0)).enabled);
        assert!(first.is_file() && second.is_file());
        app.menu_action(&ctx, Action::NewFromTemplate);
        assert!(app.project_browser.open);
        let _ = std::fs::remove_dir_all(dir);
    }

    fn dashboard_rect() -> Rect {
        Rect::from_min_max(Pos2::new(300.0, 20.0), Pos2::new(1180.0, 760.0))
    }
    fn render(
        app: &mut SymphosApp,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0))),
                events,
                ..Default::default()
            },
            |ui| {
                let actions = app.manager.results(
                    ui,
                    Rect::from_min_max(Pos2::new(0.0, 20.0), Pos2::new(242.0, 760.0)),
                    &app.theme,
                    &app.storage,
                    None,
                    None,
                );
                app.manager_actions(actions);
                app.dashboard(ui, dashboard_rect(), &AnalysisFrame::default());
            },
        );
        output.textures_delta.clear();
        output
    }
    fn button(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }
    #[test]
    fn library_drag_adds_a_pane_and_center_drop_replaces_without_adding() {
        let mut app = app();
        let ctx = egui::Context::default();
        render(&mut app, &ctx, vec![]);
        let output = render(&mut app, &ctx, vec![]);
        let source = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == ModuleKind::Spectrum.label() => {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap();
        let target = Pos2::new(305.0, 180.0);
        render(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(source), button(source, true)],
        );
        render(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(source + Vec2::new(15.0, 0.0))],
        );
        assert!(egui::DragAndDrop::has_payload_of_type::<DragPayload>(&ctx));
        render(&mut app, &ctx, vec![egui::Event::PointerMoved(target)]);
        render(&mut app, &ctx, vec![button(target, false)]);
        assert_eq!(app.open_panes().len(), 5);
        assert_eq!(app.panes[app.selected_pane].kind, ModuleKind::Spectrum);
        egui::DragAndDrop::set_payload(&ctx, DragPayload::Component(ModuleKind::Oscilloscope));
        let cell = app
            .tiles
            .as_ref()
            .unwrap()
            .geometry(dashboard_rect())
            .0
            .into_iter()
            .find(|(id, _)| *id == 0)
            .unwrap()
            .1;
        render(
            &mut app,
            &ctx,
            vec![
                egui::Event::PointerMoved(cell.center()),
                button(cell.center(), true),
            ],
        );
        render(&mut app, &ctx, vec![button(cell.center(), false)]);
        assert_eq!(app.open_panes().len(), 5);
        assert_eq!(app.panes[0].kind, ModuleKind::Oscilloscope);
    }
    mod browser_tests;
    #[path = "macro_mapping_tests.rs"]
    mod macro_mapping_tests;
    mod presentation_tests;
    fn workspace_frame(
        app: &mut SymphosApp,
        ctx: &egui::Context,
        now: Instant,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0))),
                events,
                ..Default::default()
            },
            |ui| {
                app.handle_shortcut(ui.ctx(), &AnalysisFrame::default(), now);
                let rect = ui.available_rect_before_wrap();
                app.workspace_view(ui, rect, &AnalysisFrame::default(), now);
            },
        );
        output.textures_delta.clear();
        output
    }

    #[test]
    fn undersized_native_window_does_not_invalidate_recovery() {
        let app = app();
        let ctx = egui::Context::default();
        let mut input = egui::RawInput::default();
        input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .inner_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(960., 680.)));
        let mut output = ctx.run_ui(input, |ui| {
            let state = app.workspace(ui.ctx());
            assert_eq!(
                state.window_size,
                Some([960., crate::workspace::MIN_WINDOW_SIZE[1]])
            );
            assert!(state.validate());
        });
        output.textures_delta.clear();
    }

    #[test]
    fn arrow_keys_navigate_macros_reveal_selection_and_leave_focused_controls_alone() {
        let mut app = app();
        let ctx = egui::Context::default();
        let now = Instant::now();
        let macros = app.scene_macros.slots.clone();
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == "Macro 1" => {
                    Some(text.pos + text.galley.size() * 0.5)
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
        assert_eq!(app.inspecting_macro, Some(0));
        let key = |key, modifiers| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        for (keycode, expected) in [
            (egui::Key::ArrowLeft, 0),
            (egui::Key::ArrowRight, 1),
            (egui::Key::ArrowDown, 2),
            (egui::Key::ArrowUp, 1),
        ] {
            workspace_frame(
                &mut app,
                &ctx,
                now,
                vec![key(keycode, egui::Modifiers::NONE)],
            );
            assert_eq!(app.inspecting_macro, Some(expected));
        }
        let field = egui::Id::new("navigation-focused-control");
        ctx.memory_mut(|m| m.request_focus(field));
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![key(egui::Key::ArrowRight, egui::Modifiers::NONE)],
        );
        assert_eq!(
            app.inspecting_macro,
            Some(1),
            "a focused control owns its arrows"
        );
        ctx.memory_mut(|m| m.surrender_focus(field));
        app.settings_window.open = true;
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![key(egui::Key::ArrowRight, egui::Modifiers::NONE)],
        );
        assert_eq!(app.inspecting_macro, Some(1));
        app.settings_window.open = false;
        egui::Popup::open_id(&ctx, egui::Id::new("navigation-test-menu"));
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![key(egui::Key::ArrowRight, egui::Modifiers::NONE)],
        );
        assert_eq!(app.inspecting_macro, Some(1));
        egui::Popup::close_all(&ctx);
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![key(egui::Key::ArrowRight, egui::Modifiers::SHIFT)],
        );
        assert_eq!(app.inspecting_macro, Some(1));
        for _ in 0..16 {
            workspace_frame(
                &mut app,
                &ctx,
                now,
                vec![key(egui::Key::ArrowRight, egui::Modifiers::NONE)],
            );
        }
        assert_eq!(app.inspecting_macro, Some(11));
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        let (clip, label) = out
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == "Macro 12" => Some((
                    shape.clip_rect,
                    Rect::from_min_size(text.pos, text.galley.size()),
                )),
                _ => None,
            })
            .unwrap();
        assert!(
            clip.contains_rect(label),
            "the selected macro must scroll into view"
        );
        assert_eq!(app.scene_macros.slots, macros);
        assert!(!app.history.can_undo(), "selection is not a creative edit");
    }

    #[test]
    fn arrow_keys_follow_signal_mixer_order_and_include_the_permanent_input() {
        let mut app = app();
        let ctx = egui::Context::default();
        let now = Instant::now();
        let (a, b, c, bank) = {
            let mut panel = app.signal_ui.lock().unwrap();
            let a = panel.bank.add_source(crate::signals::Input::Lfo).unwrap();
            let b = panel
                .bank
                .add_source(crate::signals::Input::System)
                .unwrap();
            let c = panel.bank.add_source(crate::signals::Input::Midi).unwrap();
            panel.bank.insert_channel(b, 0);
            panel.selected = Some(a);
            panel.selected_insert = Some((a, 99));
            panel.show_signals = true;
            (a, b, c, panel.bank.clone())
        };
        app.scene_macros.open = false;
        app.inspecting_macro = None;
        app.inspecting_signal = true;
        workspace_frame(&mut app, &ctx, now, vec![]);
        for (key, expected) in [
            (egui::Key::ArrowRight, c),
            (egui::Key::ArrowDown, c),
            (egui::Key::ArrowRight, c),
            (egui::Key::ArrowLeft, a),
            (egui::Key::ArrowUp, b),
            (egui::Key::ArrowLeft, crate::signals::ui::MASTER_ID),
            (egui::Key::ArrowLeft, crate::signals::ui::MASTER_ID),
        ] {
            workspace_frame(
                &mut app,
                &ctx,
                now,
                vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            let panel = app.signal_ui.lock().unwrap();
            assert_eq!(panel.selected, Some(expected));
            assert!(panel.selected_insert.is_none());
            assert_eq!(panel.bank, bank);
        }
        assert!(!app.history.can_undo());
    }

    #[test]
    fn delete_key_clears_selected_macro_only_and_can_be_undone() {
        for key in [egui::Key::Delete, egui::Key::Backspace] {
            let mut app = app();
            app.studio.instrument_macros = true;
            let ctx = egui::Context::default();
            let now = Instant::now();
            app.scene_macros.slots[0].name = Some("Delete me".into());
            app.scene_macros.slots[1].name = Some("Keep me".into());
            app.inspecting_macro = Some(0);
            let macros = app.scene_macros.clone();
            let panes = app
                .panes
                .iter()
                .map(ModulePane::copy_settings)
                .collect::<Vec<_>>();
            let event = || egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            };
            let field = egui::Id::new("macro-delete-test-text");
            ctx.data_mut(|data| data.insert_temp(field, String::new()));
            ctx.memory_mut(|m| m.request_focus(field));
            workspace_frame(&mut app, &ctx, now, vec![event()]);
            assert_eq!(app.scene_macros.slots, macros.slots);
            ctx.memory_mut(|m| m.surrender_focus(field));
            app.settings_window.open = true;
            workspace_frame(&mut app, &ctx, now, vec![event()]);
            assert_eq!(app.scene_macros.slots, macros.slots);
            app.settings_window.open = false;
            workspace_frame(&mut app, &ctx, now, vec![]);
            app.begin_edit(true);
            workspace_frame(&mut app, &ctx, now, vec![event()]);
            app.finish_edit();
            assert_eq!(app.scene_macros.slots[0], crate::macros::Slot::default());
            assert_eq!(app.scene_macros.slots[1], macros.slots[1]);
            assert_eq!(
                app.panes
                    .iter()
                    .map(ModulePane::copy_settings)
                    .collect::<Vec<_>>(),
                panes
            );
            app.undo_edit(false);
            assert_eq!(app.scene_macros.slots, macros.slots);
        }
    }

    #[test]
    fn delete_key_targets_selected_insert_or_signal_and_respects_text_and_modals() {
        for key in [egui::Key::Delete, egui::Key::Backspace] {
            let mut app = app();
            let ctx = egui::Context::default();
            app.inspecting_signal = true;
            let (id, insert) = {
                let mut panel = app.signal_ui.lock().unwrap();
                let id = panel.bank.add_source(crate::signals::Input::Lfo).unwrap();
                let d = panel.bank.channels.iter_mut().find(|d| d.id == id).unwrap();
                let insert = d
                    .inserts
                    .as_mut()
                    .unwrap()
                    .add(d.input, 0, crate::signals::inserts::Effect::Invert)
                    .unwrap();
                panel.selected = Some(id);
                panel.selected_insert = Some((id, insert));
                (id, insert)
            };
            let event = || egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            };
            let render = |app: &mut SymphosApp, events| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        events,
                        ..Default::default()
                    },
                    |ui| app.handle_shortcut(ui.ctx(), &AnalysisFrame::default(), Instant::now()),
                );
                output.textures_delta.clear();
            };
            app.settings_window.open = true;
            render(&mut app, vec![event()]);
            assert_eq!(
                app.signal_ui.lock().unwrap().selected_insert,
                Some((id, insert))
            );
            app.settings_window.open = false;
            render(&mut app, vec![]);
            let field = egui::Id::new("delete-test-text");
            ctx.data_mut(|d| d.insert_temp(field, String::new()));
            ctx.memory_mut(|m| m.request_focus(field));
            render(&mut app, vec![event()]);
            assert_eq!(
                app.signal_ui.lock().unwrap().selected_insert,
                Some((id, insert))
            );
            ctx.memory_mut(|m| m.surrender_focus(field));
            ctx.data_mut(|d| d.remove::<String>(field));
            render(&mut app, vec![]);
            render(&mut app, vec![event()]);
            {
                let panel = app.signal_ui.lock().unwrap();
                let channel = panel.bank.channels.iter().find(|d| d.id == id).unwrap();
                assert!(channel.inserts.as_ref().unwrap().stages.is_empty());
            }
            render(&mut app, vec![]);
            render(&mut app, vec![event()]);
            assert!(
                !app.signal_ui
                    .lock()
                    .unwrap()
                    .bank
                    .channels
                    .iter()
                    .any(|d| d.id == id)
            );
        }
    }

    fn component_browser_toggle(ctx: &egui::Context) -> Pos2 {
        // Linux has an in-window Menu button before +; macOS uses its native
        // menu bar. Read the actual response bounds instead of guessing a pixel.
        ctx.data(|data| {
            data.get_temp::<Rect>(egui::Id::new("test-component-browser-toggle"))
                .expect("component browser toggle was rendered")
                .center()
        })
    }

    fn scroll_workspace_inspector(
        app: &mut SymphosApp,
        ctx: &egui::Context,
        now: Instant,
        distance: f32,
    ) -> egui::FullOutput {
        let pointer = ctx.content_rect().right_center() - Vec2::new(45.0, 0.0);
        workspace_frame(
            app,
            ctx,
            now,
            vec![
                egui::Event::PointerMoved(pointer),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0.0, -distance),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        settle_drawers(app, ctx, now);
        workspace_frame(app, ctx, now, vec![])
    }

    fn settle_drawers(app: &mut SymphosApp, ctx: &egui::Context, now: Instant) {
        for _ in 0..20 {
            workspace_frame(app, ctx, now, vec![]);
        }
    }

    #[test]
    fn single_toolbar_icon_toggles_browser_without_affecting_docks() {
        let mut app = app();
        app.manager.library_open = false;
        app.scene_macros.open = true;
        let ctx = egui::Context::default();
        let now = Instant::now();
        settle_drawers(&mut app, &ctx, now);
        let before = app.capture_scene().creative_fingerprint();
        let top = component_browser_toggle(&ctx);
        assert!(top.y < workspace_ui::NAV_HEIGHT);
        assert!(app.scene_library.canvas.unwrap().left() <= 12.);
        for (pos, open) in [(top, true), (top, false), (top, true)] {
            workspace_frame(&mut app, &ctx, now, vec![egui::Event::PointerMoved(pos)]);
            workspace_frame(&mut app, &ctx, now, vec![button(pos, true)]);
            workspace_frame(&mut app, &ctx, now, vec![button(pos, false)]);
            assert_eq!(app.manager.library_open, open);
            assert!(app.scene_macros.open);
            assert!(!app.signal_ui.lock().unwrap().show_signals);
        }
        settle_drawers(&mut app, &ctx, now);
        assert_eq!(app.capture_scene().creative_fingerprint(), before);
        app.toggle_panel_fullscreen(0, now);
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        assert_eq!(app.scene_library.canvas.unwrap(), ctx.content_rect());
        assert!(!out.shapes.iter().any(
            |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == "Primitives")
        ));
        app.toggle_panel_fullscreen(0, now);
        settle_drawers(&mut app, &ctx, now);
        assert!(app.manager.library_open);
        assert!(app.scene_library.canvas.unwrap().left() > 0.0);
    }

    #[test]
    fn disk_media_drop_creates_mixer_channels_and_reopens_project() {
        use crate::media::files::{AssetRef, Kind};
        let mut app = app();
        let image = AssetRef {
            id: "a".repeat(32),
            name: "Image.png".into(),
            kind: Kind::Image,
            bytes: 1_000_000,
        };
        let video = AssetRef {
            id: "b".repeat(32),
            name: "Video.mov".into(),
            kind: Kind::Video,
            bytes: 10_000_000,
        };
        let old_count = app.open_panes().len();
        let target = app.open_panes()[0];
        app.add_media(
            workspace_ui::MediaPayload::Disk(image.clone()),
            target,
            Edge::Right,
        );
        assert_eq!(app.open_panes().len(), old_count + 1);
        let image_index = app.selected_pane;
        assert_eq!(app.panes[image_index].kind, ModuleKind::Image);
        assert!(app.panes[image_index].layer.as_ref().unwrap().visible);
        assert_eq!(
            app.panes[image_index].copy_settings().media_asset(),
            Some(&image)
        );
        app.add_media(
            workspace_ui::MediaPayload::Disk(video.clone()),
            target,
            Edge::Center,
        );
        assert_eq!(app.open_panes().len(), old_count + 1);
        assert_eq!(app.selected_pane, target);
        assert_eq!(app.panes[target].kind, ModuleKind::Video);
        assert_eq!(
            app.panes[target].copy_settings().media_asset(),
            Some(&video)
        );
        let state = app.workspace(&egui::Context::default());
        assert!(state.validate());
        let project = crate::project::Project::capture(state);
        let decoded =
            crate::project::Project::decode(&serde_json::to_vec(&project).unwrap()).unwrap();
        assert!(decoded.scenes == project.scenes);
        let catalog = crate::media::catalog(&decoded.scenes, &app.panes);
        assert_eq!(catalog.disk.len(), 2);
        assert!(catalog.disk.contains(&image) && catalog.disk.contains(&video));
    }

    #[test]
    fn media_browser_drag_replaces_a_pane_with_video() {
        use crate::media::files::{AssetRef, Kind};
        let mut app = app();
        let video = AssetRef {
            id: "c".repeat(32),
            name: "Dragged.mov".into(),
            kind: Kind::Video,
            bytes: 42000,
        };
        crate::media::remember_asset(&mut app.scenes.media, video.clone());
        app.manager.library_open = true;
        app.manager.browser_tab = workspace_ui::BrowserTab::Media;
        let ctx = egui::Context::default();
        let now = Instant::now();
        settle_drawers(&mut app, &ctx, now);
        let start = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("test-media-disk", &video.id))))
            .unwrap()
            .center();
        let target = app.open_panes()[0];
        let end = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("test-pane-canvas", target))))
            .unwrap()
            .center();
        let count = app.open_panes().len();
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(start), button(start, true)],
        );
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(start.lerp(end, 0.5))],
        );
        workspace_frame(&mut app, &ctx, now, vec![egui::Event::PointerMoved(end)]);
        workspace_frame(&mut app, &ctx, now, vec![button(end, false)]);
        assert_eq!(app.open_panes().len(), count);
        assert_eq!(app.panes[target].kind, ModuleKind::Video);
        assert_eq!(
            app.panes[target].copy_settings().media_asset(),
            Some(&video)
        );
    }

    #[test]
    fn media_tool_switches_the_shared_drawer_and_keeps_project_images_through_undo() {
        let mut app = app();
        let ctx = egui::Context::default();
        let now = Instant::now();
        app.manager.library_open = true;
        settle_drawers(&mut app, &ctx, now);
        let before = app.capture_scene().creative_fingerprint();
        let media = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new("test-media-tool")))
            .unwrap();
        let visualizers = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new("test-visualizer-tool")))
            .unwrap();
        assert!(media.top() > visualizers.bottom());
        let click = |app: &mut SymphosApp, pos| {
            workspace_frame(app, &ctx, now, vec![egui::Event::PointerMoved(pos)]);
            workspace_frame(app, &ctx, now, vec![button(pos, true)]);
            workspace_frame(app, &ctx, now, vec![button(pos, false)]);
            settle_drawers(app, &ctx, now);
        };
        click(&mut app, media.center());
        assert!(app.manager.library_open);
        assert!(app.manager.browser_tab == workspace_ui::BrowserTab::Media);
        let output = workspace_frame(&mut app, &ctx, now, vec![]);
        assert!(output.shapes.iter().any(
            |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == "Starter landscape")
        ));
        assert_eq!(app.capture_scene().creative_fingerprint(), before);
        click(&mut app, visualizers.center());
        assert!(app.manager.library_open);
        assert!(app.manager.browser_tab == workspace_ui::BrowserTab::Visualizers);
        click(&mut app, media.center());
        let image = crate::media::tests::image("Project upload.png");
        crate::media::remember(&mut app.scenes.media, image.clone());
        app.begin_edit(true);
        assert!(app.panes[0].use_image(image.clone()));
        app.finish_edit();
        app.undo_edit(false);
        assert!(app.panes[0].imported_image().is_none());
        assert!(
            crate::media::entries(&app.scenes, &app.panes)
                .iter()
                .any(|entry| entry.image == image)
        );
        app.undo_edit(true);
        assert_eq!(app.panes[0].imported_image(), Some(&image));
        app.new_project(&ctx);
        assert!(
            crate::media::entries(&app.scenes, &app.panes)
                .iter()
                .all(|entry| entry.placeholder)
        );
    }

    #[test]
    fn inspector_image_choice_opens_generic_media_and_applies_only_to_the_requesting_pane() {
        let mut app = app();
        let ctx = egui::Context::default();
        let now = Instant::now();
        let first = crate::media::tests::image("First.png");
        let second = crate::media::tests::image("Second.png");
        app.panes[0].use_image(first.clone());
        crate::media::remember(&mut app.scenes.media, second.clone());
        // Same request produced by the inspector's Choose image button.
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::new(crate::media::CHOOSE_IMAGE_REQUEST), true)
        });
        app.selected_pane = 0;
        workspace_frame(&mut app, &ctx, now, vec![]);
        assert!(app.manager.library_open);
        assert!(app.manager.browser_tab == workspace_ui::BrowserTab::Media);
        assert_eq!(
            app.media_browser.picking_for.as_deref(),
            Some(app.panes[0].instance_id())
        );
        settle_drawers(&mut app, &ctx, now);
        let row = ctx
            .data(|data| data.get_temp::<Rect>(egui::Id::new(("test-media-image", 2_usize))))
            .unwrap();
        app.selected_pane = 1; // Changing selection must not redirect the image request.
        for pressed in [true, false] {
            workspace_frame(
                &mut app,
                &ctx,
                now,
                vec![
                    egui::Event::PointerMoved(row.center()),
                    button(row.center(), pressed),
                ],
            );
        }
        assert_eq!(app.panes[0].imported_image(), Some(&second));
        assert!(app.panes[1].imported_image().is_none());
        assert!(app.media_browser.picking_for.is_none());
        app.undo_edit(false);
        assert_eq!(app.panes[0].imported_image(), Some(&first));
        app.media_browser.picking_for = Some(app.panes[0].instance_id().to_owned());
        workspace_frame(
            &mut app,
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
        assert!(app.media_browser.picking_for.is_none());
        assert_eq!(app.panes[0].imported_image(), Some(&first));
        // Browsing media through the tool alone must never change a pane.
        let row = ctx
            .data(|data| data.get_temp::<Rect>(egui::Id::new(("test-media-image", 0_usize))))
            .unwrap();
        for pressed in [true, false] {
            workspace_frame(
                &mut app,
                &ctx,
                now,
                vec![
                    egui::Event::PointerMoved(row.center()),
                    button(row.center(), pressed),
                ],
            );
        }
        assert_eq!(app.panes[0].imported_image(), Some(&first));
    }

    #[test]
    fn component_browser_resize_keeps_panes_and_inspector_and_resets_on_double_click() {
        let mut app = app();
        let ctx = egui::Context::default();
        let now = Instant::now();
        app.manager.library_open = true;
        app.sidebar_open = true;
        let panes = app.open_panes();
        let frame = |app: &mut SymphosApp, events| workspace_frame(app, &ctx, now, events);
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        // Real browser edge, alongside the rows: resizing must not drag/add a component.
        let margin = workspace_margin(app.appearance.show_panel_gaps);
        let half_gap = workspace_ui::dock_inset(app.appearance.show_panel_gaps) * 0.5;
        let start = Pos2::new(app.scene_library.canvas.unwrap().left() - half_gap, 180.0);
        frame(
            &mut app,
            vec![egui::Event::PointerMoved(start), button(start, true)],
        );
        let end = Pos2::new(320.0 + margin + half_gap, 180.0);
        frame(&mut app, vec![egui::Event::PointerMoved(end)]);
        frame(&mut app, vec![button(end, false)]);
        assert_eq!(app.library_width, 320.0);
        assert_eq!(app.open_panes(), panes);
        assert!(app.sidebar_open);
        assert!(!egui::DragAndDrop::has_any_payload(&ctx));
        let saved = app.workspace(&ctx);
        assert_eq!(
            Session::decode(&serde_json::to_vec(&saved).unwrap())
                .unwrap()
                .library_width,
            320.0
        );
        let toggle = component_browser_toggle(&ctx);
        for expected in [false, true] {
            frame(
                &mut app,
                vec![egui::Event::PointerMoved(toggle), button(toggle, true)],
            );
            frame(&mut app, vec![button(toggle, false)]);
            assert_eq!(app.manager.library_open, expected);
            assert_eq!(app.library_width, 320.0);
        }
        // Separate the resize gesture from the rapid hide/show clicks so egui
        // does not classify this sequence as a triple click.
        for _ in 0..40 {
            frame(&mut app, vec![]);
        }
        let end = Pos2::new(app.scene_library.canvas.unwrap().left() - half_gap, 180.0);
        for _ in 0..2 {
            frame(
                &mut app,
                vec![egui::Event::PointerMoved(end), button(end, true)],
            );
            frame(&mut app, vec![button(end, false)]);
        }
        assert_eq!(app.library_width, workspace_ui::LIBRARY_WIDTH);
        assert_eq!(app.open_panes(), panes);
    }

    #[test]
    fn clicking_scene_macros_opens_details_and_source_inspector() {
        let mut app = app();
        app.studio.instrument_macros = true;
        let ctx = egui::Context::default();
        let now = Instant::now();
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        let label = |out: &egui::FullOutput, name: &str| {
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.job.text == name => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {name}"))
        };
        let click = |app: &mut SymphosApp, pos| {
            workspace_frame(
                app,
                &ctx,
                now,
                vec![egui::Event::PointerMoved(pos), button(pos, true)],
            );
            workspace_frame(app, &ctx, now, vec![button(pos, false)]);
        };
        click(&mut app, label(&out, "Macro 1"));
        assert_eq!(app.inspecting_macro, Some(0));
        assert!(app.sidebar_open && !app.inspecting_signal);
        settle_drawers(&mut app, &ctx, now);
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        label(&out, "Macro inspector");
        click(&mut app, label(&out, "Macro 2"));
        assert_eq!(app.inspecting_macro, Some(1));
        let source = app
            .signal_ui
            .lock()
            .unwrap()
            .bank
            .add(crate::signals::Method::Band)
            .unwrap();
        app.scene_macros.slots[1].signal = Some(source);
        app.scene_macros.slots[1].target = Some(crate::macros::ParameterContext {
            external_id: None,
            pane: app.panes[0].instance_id().into(),
            kind: ModuleKind::Waterfall,
        });
        app.scene_macros.slots[1].parameter = Some(crate::macros::ParameterSpec {
            field: "height".into(),
            label: "Height".into(),
            min: 0.0,
            max: 10.0,
            safe_min: 0.0,
            safe_max: 10.0,
            default: 1.0,
            integer: false,
            logarithmic: false,
            scale: 1.0,
        });
        let mut settings = app.panes[0].copy_settings();
        crate::macros::set(&mut settings, "height", 3.0);
        app.panes[0].apply_macro_settings(&settings);
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        label(&out, "Live value");
        click(&mut app, label(&out, "Reset value"));
        assert_eq!(
            crate::macros::get(&app.panes[0].copy_settings(), "height"),
            Some(1.0)
        );
        let out = scroll_workspace_inspector(&mut app, &ctx, now, 240.0);
        click(&mut app, label(&out, "Inspect source"));
        assert!(app.inspecting_signal);
        assert!(app.inspecting_macro.is_none());
        assert_eq!(app.signal_ui.lock().unwrap().selected, Some(source));
        app.scene_macros.open = true;
        app.signal_ui.lock().unwrap().show_signals = false;
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        click(&mut app, label(&out, "Macro 1"));
        app.inspect_panel(0);
        assert!(app.inspecting_macro.is_none());
    }

    #[test]
    fn signal_inspector_navbar_toggle_hides_drawer_and_expands_mixer_without_visualizer_panes() {
        let mut app = app();
        let ctx = egui::Context::default();
        let now = Instant::now();
        app.signal_ui.lock().unwrap().show_signals = true;
        app.tiles = None;
        app.sidebar_open = true;
        let visible = |out: &egui::FullOutput| {
            out.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text=="Signal inspector"))
        };
        workspace_frame(&mut app, &ctx, now, vec![]);
        assert!(visible(&workspace_frame(&mut app, &ctx, now, vec![])));
        let toggle = Pos2::new(1179.0, 21.0);
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(toggle), button(toggle, true)],
        );
        workspace_frame(&mut app, &ctx, now, vec![button(toggle, false)]);
        assert!(!app.sidebar_open);
        // The closing inspector remains visible until the slide finishes.
        for _ in 0..20 {
            workspace_frame(&mut app, &ctx, now, vec![]);
        }
        let hidden = workspace_frame(&mut app, &ctx, now, vec![]);
        assert!(!visible(&hidden));
        workspace_frame(&mut app, &ctx, now, vec![button(toggle, true)]);
        workspace_frame(&mut app, &ctx, now, vec![button(toggle, false)]);
        assert!(app.sidebar_open);
        for _ in 0..20 {
            workspace_frame(&mut app, &ctx, now, vec![]);
        }
        let restored = workspace_frame(&mut app, &ctx, now, vec![]);
        assert!(visible(&restored));
    }

    #[test]
    fn footer_docks_are_centered_and_fps_only_changes_the_display_target() {
        let mut app = app();
        let ctx = egui::Context::default();
        let now = Instant::now();
        workspace_frame(&mut app, &ctx, now, vec![]);
        workspace_frame(&mut app, &ctx, now, vec![]);
        let nav = |name| {
            ctx.data(|d| {
                d.get_temp::<Rect>(egui::Id::new(("test-dock-toggle", name)))
                    .unwrap()
            })
        };
        let macros = nav("Macros");
        let signals = nav("Signals");
        assert!(signals.right() <= nav("Session").left());
        assert!(nav("Session").right() <= macros.left());
        assert!((macros.center().y - signals.center().y).abs() < 0.1);
        assert!(signals.center().y > 750.0);
        assert_eq!(signals.size(), macros.size());
        assert!(
            (nav("Signals").union(macros).center().x - ctx.content_rect().center().x).abs() < 0.1
        );
        app.sidebar_open = true;
        settle_drawers(&mut app, &ctx, now);
        assert_eq!(signals, nav("Signals"));
        assert_eq!(macros, nav("Macros"));
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        assert_eq!(macros.bottom(), ctx.content_rect().bottom());
        assert!(!out.shapes.iter().any(|s| matches!(&s.shape,
            egui::Shape::Text(t) if t.pos.y < workspace_ui::NAV_HEIGHT
                && ["Panes", "Master"].contains(&t.galley.job.text.as_str())
        )));
        let fps = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new("test-footer-fps")))
            .unwrap();
        assert!(fps.left() > macros.right() && fps.center().y > 750.0);
        assert!(fps.center().y > signals.top() && fps.center().y < signals.center().y);
        let scene = app.capture_scene();
        let recording_fps = app.recording.target_fps();
        let capture = app.selected_node.clone();
        let click = |app: &mut SymphosApp, pos| {
            workspace_frame(
                app,
                &ctx,
                now,
                vec![egui::Event::PointerMoved(pos), button(pos, true)],
            );
            workspace_frame(app, &ctx, now, vec![button(pos, false)])
        };
        click(&mut app, fps.center());
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        let position = |out: &egui::FullOutput, label: &str| {
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.job.text == label => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label}"))
        };
        // A footer menu opens upward, remaining on screen and clear of the meters.
        let target = position(&out, "120 FPS");
        assert!(target.y < fps.top());
        click(&mut app, target);
        assert_eq!(app.render_fps, 120);
        assert_eq!(app.workspace(&ctx).render_fps, 120);
        assert!(app.capture_scene() == scene);
        assert_eq!(app.recording.target_fps(), recording_fps);
        assert_eq!(app.selected_node, capture);

        assert!(
            ctx.data(|d| d.get_temp::<Rect>(egui::Id::new(("test-dock-toggle", "Controller"))))
                .is_none()
        );
    }

    #[test]
    fn controller_settings_are_available_without_a_device() {
        let mut app = app();
        let ctx = egui::Context::default();
        app.settings_window.category = settings::Category::Controller;
        app.settings_window.open = true;
        let mut render = || {
            ctx.run_ui(Default::default(), |ui| {
                app.show_settings(ui.ctx(), &AnalysisFrame::default())
            })
        };
        render().textures_delta.clear();
        let mut out = render();
        out.textures_delta.clear();
        assert!(
            out.shapes
                .iter()
                .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text=="Gamepad"))
        );
    }

    #[test]
    fn bottom_docks_switch_resize_and_route_inspection_without_creating_sources() {
        let mut app = app();
        let ctx = egui::Context::default();
        let now = Instant::now();
        let source = app
            .signal_ui
            .lock()
            .unwrap()
            .bank
            .add_source(crate::signals::Input::System)
            .unwrap();
        let label = |out: &egui::FullOutput, name: &str| {
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.job.text == name => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {name}"))
        };
        let click = |app: &mut SymphosApp, pos| {
            workspace_frame(
                app,
                &ctx,
                now,
                vec![egui::Event::PointerMoved(pos), button(pos, true)],
            );
            workspace_frame(app, &ctx, now, vec![button(pos, false)]);
        };
        workspace_frame(&mut app, &ctx, now, vec![]);
        workspace_frame(&mut app, &ctx, now, vec![]);
        click(
            &mut app,
            ctx.data(|d| {
                d.get_temp::<Rect>(egui::Id::new(("test-dock-toggle", "Signals")))
                    .unwrap()
                    .center()
            }),
        );
        assert!(app.signal_ui.lock().unwrap().show_signals);
        assert!(!app.scene_macros.open);
        assert_eq!(app.open_panes().len(), 4);
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        let _source = label(&out, "System audio");
        assert!(ctx.data(|d| {
            d.get_temp::<Rect>(egui::Id::new(("test-source-routes", source)))
                .is_some()
        }));
        let channel = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("test-audio-source", source))))
            .unwrap()
            .center();
        click(&mut app, channel);
        assert!(app.inspecting_signal && app.sidebar_open);
        assert_eq!(app.signal_ui.lock().unwrap().selected, Some(source));
        settle_drawers(&mut app, &ctx, now);
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        let _channel = label(&out, "System audio");
        let grip = ctx
            .read_response(egui::Id::new("signals-resize"))
            .unwrap()
            .rect
            .center();
        let old_height = app.dock_height;
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(grip), button(grip, true)],
        );
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(grip - Vec2::new(0.0, 60.0))],
        );
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![button(grip - Vec2::new(0.0, 60.0), false)],
        );
        assert!(app.dock_height > old_height + 40.0);
        let state = app.workspace(&ctx);
        assert_eq!(
            Session::decode(&serde_json::to_vec(&state).unwrap())
                .unwrap()
                .signals_height,
            app.dock_height
        );
        click(&mut app, Pos2::new(100.0, 110.0));
        assert!(!app.inspecting_signal);
        assert!(app.signal_ui.lock().unwrap().show_signals);
        workspace_frame(&mut app, &ctx, now, vec![]);
        click(
            &mut app,
            ctx.data(|d| {
                d.get_temp::<Rect>(egui::Id::new(("test-dock-toggle", "Macros")))
                    .unwrap()
                    .center()
            }),
        );
        assert!(!app.signal_ui.lock().unwrap().show_signals);
        assert!(app.scene_macros.open);
        workspace_frame(&mut app, &ctx, now, vec![]);
        click(&mut app, component_browser_toggle(&ctx));
        assert!(app.manager.library_open);
        settle_drawers(&mut app, &ctx, now);
        workspace_frame(&mut app, &ctx, now, vec![]);
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        // Allow the previous toolbar click to leave egui's triple-click window.
        settle_drawers(&mut app, &ctx, now);
        let rings = label(&out, "3D Rings");
        click(&mut app, rings);
        assert_eq!(app.open_panes().len(), 4);
        click(&mut app, rings);
        assert_eq!(app.open_panes().len(), 5);
        assert_eq!(app.panes[app.selected_pane].kind, ModuleKind::Rings);
        assert_eq!(app.signal_ui.lock().unwrap().bank.channels.len(), 1);
    }

    #[test]
    fn bottom_docks_stay_open_and_resize_after_dragging_past_minimum() {
        let mut app = app();
        let ctx = egui::Context::default();
        let now = Instant::now();
        let click_tab = |app: &mut SymphosApp, name: &'static str| {
            workspace_frame(app, &ctx, now, vec![]);
            let pos = ctx
                .data(|d| d.get_temp::<Rect>(egui::Id::new(("test-dock-toggle", name))))
                .unwrap()
                .center();
            workspace_frame(
                app,
                &ctx,
                now,
                vec![egui::Event::PointerMoved(pos), button(pos, true)],
            );
            workspace_frame(app, &ctx, now, vec![button(pos, false)]);
            workspace_frame(app, &ctx, now, vec![]);
        };
        let tab_grip = |name| {
            ctx.read_response(egui::Id::new(name))
                .unwrap()
                .rect
                .center()
        };
        click_tab(&mut app, "Signals");
        let grip = tab_grip("signals-resize");
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(grip), button(grip, true)],
        );
        let raised = grip - Vec2::new(0.0, 45.0);
        workspace_frame(&mut app, &ctx, now, vec![egui::Event::PointerMoved(raised)]);
        workspace_frame(&mut app, &ctx, now, vec![button(raised, false)]);
        let saved_height = app.dock_height;
        assert_eq!(saved_height, workspace::default_macros_height() + 45.0);
        let raised_canvas_bottom = app.scene_library.canvas.unwrap().bottom();
        let session = app.workspace(&ctx);
        assert_eq!(session.signals_height, saved_height);
        assert_eq!(session.macros_height, saved_height);

        for (tab, id) in [
            ("Session", "session-resize"),
            ("Macros", "macros-resize"),
            ("Signals", "signals-resize"),
        ] {
            click_tab(&mut app, tab);
            assert_eq!(
                app.scene_library.canvas.unwrap().bottom(),
                raised_canvas_bottom
            );
            let start = tab_grip(id);
            workspace_frame(
                &mut app,
                &ctx,
                now,
                vec![egui::Event::PointerMoved(start), button(start, true)],
            );
            let smaller = start + Vec2::new(0.0, 24.0);
            workspace_frame(
                &mut app,
                &ctx,
                now,
                vec![egui::Event::PointerMoved(smaller)],
            );
            assert_eq!(
                app.scene_library.canvas.unwrap().bottom(),
                raised_canvas_bottom + 24.0
            );
            let past_minimum =
                start + Vec2::new(0.0, saved_height - MIN_PERFORMANCE_DOCK_HEIGHT + 8.0);
            workspace_frame(
                &mut app,
                &ctx,
                now,
                vec![egui::Event::PointerMoved(past_minimum)],
            );
            let minimum_canvas_bottom = app.scene_library.canvas.unwrap().bottom();
            let overdrag = past_minimum + Vec2::new(0.0, 80.0);
            workspace_frame(
                &mut app,
                &ctx,
                now,
                vec![egui::Event::PointerMoved(overdrag)],
            );
            assert_eq!(
                app.scene_library.canvas.unwrap().bottom(),
                minimum_canvas_bottom
            );
            let reverse = overdrag - Vec2::new(0.0, 20.0);
            workspace_frame(
                &mut app,
                &ctx,
                now,
                vec![egui::Event::PointerMoved(reverse)],
            );
            assert_eq!(
                app.scene_library.canvas.unwrap().bottom(),
                minimum_canvas_bottom - 20.0
            );
            workspace_frame(
                &mut app,
                &ctx,
                now,
                vec![egui::Event::PointerMoved(overdrag), button(overdrag, false)],
            );
            assert_eq!(app.dock_height, MIN_PERFORMANCE_DOCK_HEIGHT);
            workspace_frame(&mut app, &ctx, now, vec![]);
            let grip = tab_grip(id);
            let hovered =
                workspace_frame(&mut app, &ctx, now, vec![egui::Event::PointerMoved(grip)]);
            assert_eq!(
                hovered.platform_output.cursor_icon,
                egui::CursorIcon::ResizeVertical,
                "{tab} grip at {grip:?}"
            );
            workspace_frame(
                &mut app,
                &ctx,
                now,
                vec![egui::Event::PointerMoved(grip), button(grip, true)],
            );
            let raised = grip - Vec2::new(0.0, saved_height - MIN_PERFORMANCE_DOCK_HEIGHT);
            workspace_frame(&mut app, &ctx, now, vec![egui::Event::PointerMoved(raised)]);
            workspace_frame(&mut app, &ctx, now, vec![button(raised, false)]);
            assert_eq!(app.dock_height, saved_height, "{tab}");
            click_tab(&mut app, tab);
            assert!(app.scene_library.canvas.unwrap().bottom() > minimum_canvas_bottom);
            click_tab(&mut app, tab);
            assert_eq!(
                app.scene_library.canvas.unwrap().bottom(),
                raised_canvas_bottom
            );
        }
    }

    #[test]
    fn macro_dock_resizes_resets_and_persists_without_creative_changes() {
        let mut app = app();
        let ctx = egui::Context::default();
        let now = Instant::now();
        app.scene_macros.open = true;
        for fullscreen in [false, true] {
            app.panel_fullscreen = fullscreen.then_some(0);
            app.fullscreen_macros = fullscreen;
            app.dock_height = workspace::default_macros_height();
            workspace_frame(&mut app, &ctx, now, vec![]);
            workspace_frame(&mut app, &ctx, now, vec![]);
            let before = app.capture_scene().creative_fingerprint();
            let grip = ctx
                .read_response(egui::Id::new("macros-resize"))
                .unwrap()
                .rect
                .center();
            workspace_frame(
                &mut app,
                &ctx,
                now,
                vec![egui::Event::PointerMoved(grip), button(grip, true)],
            );
            let end = grip - Vec2::new(0.0, 70.0);
            let moved = workspace_frame(&mut app, &ctx, now, vec![egui::Event::PointerMoved(end)]);
            assert_eq!(
                moved.platform_output.cursor_icon,
                egui::CursorIcon::ResizeVertical
            );
            workspace_frame(&mut app, &ctx, now, vec![button(end, false)]);
            assert!((app.dock_height - workspace::default_macros_height() - 70.0).abs() < 0.1);
            assert_eq!(app.capture_scene().creative_fingerprint(), before);
            let saved = app.workspace(&ctx);
            assert_eq!(
                Session::decode(&serde_json::to_vec(&saved).unwrap())
                    .unwrap()
                    .macros_height,
                app.dock_height
            );
            // Let the drag's click history expire before double-click reset.
            for _ in 0..40 {
                workspace_frame(&mut app, &ctx, now, vec![]);
            }
            let grip = ctx
                .read_response(egui::Id::new("macros-resize"))
                .unwrap()
                .rect
                .center();
            for _ in 0..2 {
                workspace_frame(
                    &mut app,
                    &ctx,
                    now,
                    vec![egui::Event::PointerMoved(grip), button(grip, true)],
                );
                workspace_frame(&mut app, &ctx, now, vec![button(grip, false)]);
            }
            assert_eq!(
                app.dock_height,
                workspace::default_macros_height(),
                "fullscreen: {fullscreen}, grip: {grip:?}"
            );
        }
    }

    #[test]
    fn macro_dock_follows_pane_selection_and_preserves_both_banks_on_recall() {
        let mut app = app();
        app.studio.instrument_macros = true;
        let ctx = egui::Context::default();
        let now = Instant::now();
        app.sidebar_open = true;
        app.selected_pane = 0;
        workspace_frame(&mut app, &ctx, now, vec![]);
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        let source = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text == "Height" => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .expect("Waterfall height in inspector");
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(source), button(source, true)],
        );
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(source - Vec2::new(16.0, 0.0))],
        );
        assert!(egui::DragAndDrop::has_payload_of_type::<
            crate::macros::ParameterDrag,
        >(&ctx));
        let drop = Pos2::new(60.0, 650.0);
        workspace_frame(&mut app, &ctx, now, vec![egui::Event::PointerMoved(drop)]);
        workspace_frame(&mut app, &ctx, now, vec![button(drop, false)]);
        let first = app.scene_macros.slots[0].clone();
        assert_eq!(first.parameter.as_ref().unwrap().field, "height");
        assert_eq!(
            first.target.as_ref().unwrap().pane,
            app.panes[0].instance_id()
        );
        app.panes[1].kind = ModuleKind::Filament;
        app.scene_macros.add_starters(&app.panes, 1);
        app.inspect_panel(1);
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        let shows = |out: &egui::FullOutput, label: &str| {
            out.shapes
                .iter()
                .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == label))
        };
        assert!(shows(&out, "Reach"));
        assert_eq!(app.scene_macros.slots[0], first);
        app.inspect_panel(0);
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        assert!(!shows(&out, "Reach"));
        let dock_top = ctx
            .read_response(egui::Id::new("macros-resize"))
            .unwrap()
            .rect
            .center()
            .y;
        let knob = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Circle(c)
                    if (c.radius - 18.0).abs() < 0.01 && c.center.y > dock_top =>
                {
                    Some(c.center)
                }
                _ => None,
            })
            .expect("scene macro knob");
        let target_base = crate::macros::get(&app.panes[0].copy_settings(), "height").unwrap();
        let other_settings = app.panes[1].copy_settings();
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(knob), button(knob, true)],
        );
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![egui::Event::PointerMoved(knob - Vec2::new(0.0, 20.0))],
        );
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![button(knob - Vec2::new(0.0, 20.0), false)],
        );
        assert!(crate::macros::get(&app.panes[0].copy_settings(), "height").unwrap() > target_base);
        assert_eq!(app.panes[1].copy_settings(), other_settings);
        app.scene_macros.localize(&app.panes, &app.open_panes());
        app.scene_macros
            .slots_for_mut(&app.panes[1].target_context())[1]
            .name = Some("Second panel lift".into());
        let bank = app.scene_macros.clone();
        app.scenes.store(app.capture_scene());
        app.scene_action(crate::scenes::Action::New);
        assert!(app.scene_macros.slots.iter().all(|s| s.parameter.is_none()));
        app.scene_action(crate::scenes::Action::Switch(1));
        assert_eq!(app.scene_macros, bank);
        let captured = app.workspace(&ctx);
        let project = crate::project::Project::capture(captured);
        let project =
            crate::project::Project::decode(&serde_json::to_vec(&project).unwrap()).unwrap();
        assert_eq!(
            project
                .scenes
                .current()
                .unwrap()
                .state
                .macros
                .as_ref()
                .unwrap(),
            &bank
        );
        let view = app.preset_content(Scope::View).unwrap();
        let PresetContent::View { macros, panes, .. } = &view else {
            panic!("view")
        };
        assert!(macros.as_ref().unwrap().valid(panes));
        let target = app.scene_macros.slots[0].target.clone().unwrap();
        app.remove_instrument(0);
        assert!(
            app.scene_macros
                .slots_for(&target)
                .iter()
                .all(|s| s.parameter.is_none())
        );
        assert_eq!(
            app.scene_macros.slots_for(&app.panes[1].target_context())[1]
                .name
                .as_deref(),
            Some("Second panel lift")
        );
    }

    #[test]
    fn settings_palette_picker_changes_the_default_without_changing_the_scene() {
        use crate::colors::Palette;
        let mut app = app();
        app.settings_window.open = true;
        let ctx = egui::Context::default();
        apply_style(&ctx, &app.theme);
        let original = app.capture_scene();
        let frame = AnalysisFrame::default();
        let render = |app: &mut SymphosApp, events| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 900.0))),
                    events,
                    ..Default::default()
                },
                |ui| app.show_settings(ui.ctx(), &frame),
            );
            out.textures_delta.clear();
            out
        };
        let text = |out: &egui::FullOutput, name: &str| {
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.job.text == name => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {name}"))
        };
        render(&mut app, vec![]);
        let out = render(&mut app, vec![]);
        let picker = text(&out, "Default colors");
        render(
            &mut app,
            vec![egui::Event::PointerMoved(picker), button(picker, true)],
        );
        render(&mut app, vec![button(picker, false)]);
        render(&mut app, vec![]);
        let out = render(&mut app, vec![egui::Event::Text("oCeAn".into())]);
        let ocean = text(&out, "Ocean");
        render(
            &mut app,
            vec![egui::Event::PointerMoved(ocean), button(ocean, true)],
        );
        render(&mut app, vec![button(ocean, false)]);
        assert_eq!(app.appearance.default_palette, Palette::Ocean);
        assert!(app.capture_scene() == original);
        assert!(app.settings_window.open);
    }

    #[test]
    fn default_palette_changes_new_adds_and_replacements_without_recoloring_existing_panes() {
        use crate::colors::Palette;
        let mut app = app();
        let ctx = egui::Context::default();
        let original = app.panes[0].copy_settings();
        let palette = |app: &SymphosApp, id: usize| {
            let settings = serde_json::to_value(app.panes[id].copy_settings()).unwrap();
            settings.as_object().unwrap().values().next().unwrap()["palette"].clone()
        };
        app.appearance.default_palette = Palette::Ocean;
        app.add_component(ModuleKind::Sphere, 0, Edge::Right);
        let sphere = app.selected_pane;
        assert_eq!(
            palette(&app, sphere),
            serde_json::to_value(Palette::Ocean).unwrap()
        );
        let override_palette = Palette::Custom(Palette::Pearl.gradient(&app.theme));
        app.panes[sphere].set_initial_palette(override_palette);
        let custom = app.panes[sphere].copy_settings();
        app.appearance.default_palette = Palette::ClassicLed;
        app.appearance.theme = crate::theme::ThemeChoice::Graphite;
        app.apply_appearance(&ctx);
        assert_eq!(app.panes[0].copy_settings(), original);
        assert_eq!(app.panes[sphere].copy_settings(), custom);
        app.add_component(ModuleKind::Rings, sphere, Edge::Right);
        assert_eq!(
            palette(&app, app.selected_pane),
            serde_json::to_value(Palette::ClassicLed).unwrap()
        );
        app.add_component(ModuleKind::Waterfall, sphere, Edge::Center);
        assert_eq!(
            palette(&app, sphere),
            serde_json::to_value(Palette::ClassicLed).unwrap()
        );
        app.remove_instrument(sphere);
        app.appearance.default_palette = Palette::Ember;
        app.add_component(ModuleKind::Cylinder, 0, Edge::Right);
        assert_eq!(
            palette(&app, app.selected_pane),
            serde_json::to_value(Palette::Ember).unwrap()
        );
        let saved = Session::decode(&serde_json::to_vec(&app.workspace(&ctx)).unwrap()).unwrap();
        assert_eq!(saved.appearance.default_palette, Palette::Ember);
    }

    #[test]
    fn appearance_preferences_override_automatic_without_resetting_panes() {
        let mut app = app();
        let ctx = egui::Context::default();
        app.appearance.theme = crate::theme::ThemeChoice::Graphite;
        app.appearance.ui_scale = Some(1.25);
        app.panes[0].last_capture = 42;
        app.apply_appearance(&ctx);
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
        app.automatic_theme = crate::theme::ThemeChoice::Ember.resolve(&AppTheme::default());
        app.automatic_scale = 1.1;
        app.apply_appearance(&ctx);
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
        assert_eq!(app.theme.name, "Graphite");
        assert_eq!(ctx.zoom_factor(), 1.25);
        assert_eq!(app.panes[0].last_capture, 42);
        app.appearance = AppearancePreferences::default();
        app.apply_appearance(&ctx);
        assert_eq!(app.theme.name, "Live dark");
        app.appearance.theme = crate::theme::ThemeChoice::Automatic;
        app.apply_appearance(&ctx);
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
        assert_eq!(app.theme.name, "Ember");
        assert_eq!(ctx.zoom_factor(), 1.1);
        assert_eq!(app.panes[0].last_capture, 42);
    }

    #[test]
    fn gui_skins_preserve_visual_colors_frozen_frames_and_component_settings() {
        let mut app = app();
        let ctx = egui::Context::default();
        apply_style(&ctx, &app.theme);
        app.panes[0].kind = ModuleKind::Waveform;
        let mut frame = AnalysisFrame {
            sample_rate: 48_000,
            ..Default::default()
        };
        frame.waveform_left = (0..2048).map(|i| (i as f32 * 0.025).sin() * 0.6).collect();
        frame.waveform_right = frame.waveform_left.clone();
        app.panes[0].toggle_freeze(&frame, Instant::now());
        let settings = app.panes[0].copy_settings();
        let render = |app: &mut SymphosApp| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0))),
                    ..Default::default()
                },
                |ui| {
                    app.pane(
                        ui,
                        0,
                        Rect::from_min_max(Pos2::new(10.0, 10.0), Pos2::new(1100.0, 700.0)),
                        &frame,
                    );
                },
            );
            output.textures_delta.clear();
            output
                .shapes
                .into_iter()
                .filter(|s| s.clip_rect.top() > 40.0)
                .map(|s| s.shape)
                .collect::<Vec<_>>()
        };
        render(&mut app);
        let before = render(&mut app);
        assert!(!before.is_empty());
        for choice in [
            crate::theme::ThemeChoice::Resolve,
            crate::theme::ThemeChoice::Live,
        ] {
            app.appearance.theme = choice;
            app.apply_appearance(&ctx);
            assert_ne!(app.theme.accent, app.automatic_theme.accent);
            assert_eq!(
                render(&mut app),
                before,
                "GUI skin must not recolor or reset the waveform"
            );
            assert!(app.panes[0].is_frozen());
            assert_eq!(app.panes[0].copy_settings(), settings);
            let restored =
                Session::decode(&serde_json::to_vec(&app.workspace(&ctx)).unwrap()).unwrap();
            assert_eq!(restored.appearance.theme, choice);
        }
    }

    #[test]
    fn settings_owns_escape_before_panel_fullscreen() {
        let mut app = app();
        let ctx = egui::Context::default();
        app.panel_fullscreen = Some(0);
        app.settings_window.open = true;
        let mut output = ctx.run_ui(Default::default(), |ui| {
            app.show_settings(ui.ctx(), &AnalysisFrame::default());
        });
        output.textures_delta.clear();
        let mut output = ctx.run_ui(
            egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ui| {
                app.handle_shortcut(ui.ctx(), &AnalysisFrame::default(), Instant::now());
                app.show_settings(ui.ctx(), &AnalysisFrame::default());
            },
        );
        output.textures_delta.clear();
        assert!(!app.settings_window.open);
        assert_eq!(app.panel_fullscreen, Some(0));
    }

    #[test]
    fn transport_and_display_buttons_are_separate_at_supported_sizes() {
        for width in [640.0, 768.0, 1024.0, 1440.0] {
            let mut app = app();
            let ctx = egui::Context::default();
            let render = |app: &mut SymphosApp, events| {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 800.))),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        app.workspace_view(
                            ui,
                            ui.available_rect_before_wrap(),
                            &AnalysisFrame::default(),
                            Instant::now(),
                        );
                    },
                );
                out.textures_delta.clear();
            };
            render(&mut app, vec![]);
            render(&mut app, vec![]);
            let bounds = |id| ctx.data(|d| d.get_temp::<Rect>(id)).unwrap();
            let play = bounds(egui::Id::new("test-clock-play"));
            let record = bounds(egui::Id::new("test-export-transport"));
            let export = bounds(egui::Id::new(("output-properties", OutputPanel::Export)));
            let display = bounds(egui::Id::new(("output-properties", OutputPanel::Display)));
            // The in-window menu on other platforms needs extra room at narrow widths.
            if cfg!(target_os = "macos") || width >= 900. {
                let controls = play.union(export);
                assert!(
                    (controls.center().x - width * 0.5).abs() < 12.,
                    "{width}: {controls:?}"
                );
            }
            assert!(record.is_positive() && record.width() == record.height());
            assert!(record.left() >= play.right() && record.left() - play.right() < 10.);
            assert!(export.left() >= record.right() && export.left() - record.right() < 10.);
            assert!(
                display.left() > export.right()
                    && display.left() > width - 130.
                    && display.right() < width - 37.
            );
            let pos = display.center();
            render(
                &mut app,
                vec![egui::Event::PointerMoved(pos), button(pos, true)],
            );
            render(&mut app, vec![button(pos, false)]);
            assert_eq!(app.studio.output_panel, Some(OutputPanel::Display));
            assert!(!app.settings_window.open);
        }
    }

    #[test]
    fn fullscreen_button_fills_window_and_escape_preserves_inspector_and_layout() {
        let mut app = app();
        app.background = crate::background::Background {
            mode: crate::background::Mode::Color,
            start: [28, 45, 68],
            ..Default::default()
        };
        let ctx = egui::Context::default();
        let now = Instant::now();
        app.sidebar_open = true;
        app.manager.library_open = true;
        let layout = app.tiles.clone();
        render(&mut app, &ctx, vec![]);
        render(&mut app, &ctx, vec![]);
        let panel = app.tiles.as_ref().unwrap().geometry(dashboard_rect()).0[0].1;
        let full = Pos2::new(panel.right() - 50.0, panel.top() + 20.0);
        render(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(full), button(full, true)],
        );
        render(&mut app, &ctx, vec![button(full, false)]);
        assert_eq!(app.panel_fullscreen, Some(0));
        let output = workspace_frame(&mut app, &ctx, now, vec![]);
        assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Rect(shape)
            if shape.fill == app.background.sample([0.5; 2]) && shape.rect == Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0)))));
        assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == "Visualizers")));
        app.show_shortcuts = true; // A hidden modal must never trap fullscreen.
        workspace_frame(
            &mut app,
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
        assert!(app.panel_fullscreen.is_none());
        assert_eq!(app.tiles, layout);
        assert!(app.sidebar_open && app.manager.library_open);
        assert!(!app.fullscreen);
    }

    #[test]
    fn fullscreen_keeps_window_controls_and_escape_restores_the_editor() {
        let mut app = app();
        app.background.mode = crate::background::Mode::Color;
        app.background.start = [56, 60, 64];
        app.panes[0].kind = ModuleKind::Rings;
        let mut saved = serde_json::to_value(app.panes[0].copy_settings()).unwrap();
        saved["Rings"]["show_gizmo"] = true.into();
        assert!(app.panes[0].paste_settings(&serde_json::from_value(saved).unwrap()));
        let settings = app.panes[0].copy_settings();
        let ctx = egui::Context::default();
        let now = Instant::now();
        app.toggle_panel_fullscreen(0, now);
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0));
        assert_eq!(
            ctx.data(|d| d.get_temp::<Rect>(egui::Id::new(("test-pane-canvas", 0)))),
            Some(bounds)
        );
        assert!(
            out.shapes
                .iter()
                .any(|shape| matches!(&shape.shape, egui::Shape::Rect(r)
            if r.rect == bounds && r.fill == egui::Color32::from_rgb(56, 60, 64)))
        );
        app.background.mode = crate::background::Mode::Linear;
        let gradient = workspace_frame(&mut app, &ctx, now, vec![]);
        assert!(
            gradient
                .shapes
                .iter()
                .any(|shape| matches!(&shape.shape, egui::Shape::Rect(r)
            if r.rect == bounds && r.fill_texture_id() != egui::TextureId::default()))
        );
        assert!(!out.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(t)
            if ["3D Rings", "Press Esc to exit fullscreen", "Components", "Signals", "Macros", "X", "Y", "Z"].contains(&t.galley.job.text.as_str()))));
        assert!(
            !out.shapes
                .iter()
                .any(|shape| matches!(&shape.shape, egui::Shape::Rect(r)
            if r.rect == bounds && r.stroke.width > 0.0))
        );
        assert!(
            !out.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .iter()
                .any(|cmd| matches!(cmd, egui::ViewportCommand::Decorations(_)))
        );
        assert_eq!(app.panes[0].copy_settings(), settings);
        let out = workspace_frame(
            &mut app,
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
        assert!(app.panel_fullscreen.is_none());
        assert!(
            !out.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .iter()
                .any(|cmd| matches!(cmd, egui::ViewportCommand::Decorations(_)))
        );
        app.toggle_panel_fullscreen(0, now);
        workspace_frame(&mut app, &ctx, now, vec![]);
        app.pane_action(0, pane_menu::Action::Inspect, &AnalysisFrame::default());
        assert!(app.panel_fullscreen.is_none());
        assert!(app.sidebar_open);
    }

    #[test]
    fn workspace_grips_and_splitters_keep_their_cursors_while_dragging() {
        let mut app = app();
        let ctx = egui::Context::default();
        let now = Instant::now();
        settle_drawers(&mut app, &ctx, now);
        let canvas = app.scene_library.canvas.unwrap();
        let (leaves, dividers) = app.tiles.as_ref().unwrap().geometry(canvas);
        let grip = leaves[0].1.min + Vec2::new(17.0, 20.0);
        let cases = std::iter::once((grip, egui::CursorIcon::Grab, egui::CursorIcon::Grabbing))
            .chain(dividers.iter().map(|d| {
                let icon = if d.axis == Axis::Horizontal {
                    egui::CursorIcon::ResizeHorizontal
                } else {
                    egui::CursorIcon::ResizeVertical
                };
                (d.handle.center(), icon, icon)
            }))
            .collect::<Vec<_>>();
        for (pos, hover, dragging) in cases {
            // Each splitter starts from the same layout; earlier resize gestures
            // must not invalidate the next handle's coordinates.
            let mut app = self::app();
            let ctx = egui::Context::default();
            settle_drawers(&mut app, &ctx, now);
            let out = workspace_frame(&mut app, &ctx, now, vec![egui::Event::PointerMoved(pos)]);
            assert_eq!(out.platform_output.cursor_icon, hover, "hover at {pos:?}");
            workspace_frame(&mut app, &ctx, now, vec![button(pos, true)]);
            let end = pos + Vec2::new(24.0, 24.0);
            let out = workspace_frame(&mut app, &ctx, now, vec![egui::Event::PointerMoved(end)]);
            assert_eq!(
                out.platform_output.cursor_icon, dragging,
                "drag from {pos:?}"
            );
            // Cancel pane rearrangement without dropping it into another pane.
            workspace_frame(
                &mut app,
                &ctx,
                now,
                vec![
                    egui::Event::Key {
                        key: egui::Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Default::default(),
                    },
                    button(end, false),
                ],
            );
        }
    }

    #[test]
    fn blank_clicks_clear_pane_highlight_and_headers_restore_it() {
        let mut app = app();
        let ctx = egui::Context::default();
        let now = Instant::now();
        app.inspect_panel(0);
        settle_drawers(&mut app, &ctx, now);
        let cells = app
            .tiles
            .as_ref()
            .unwrap()
            .geometry(app.scene_library.canvas.unwrap())
            .0;
        let first = cells.iter().find(|(id, _)| *id == 0).unwrap().1;
        let second = cells.iter().find(|(id, _)| *id == 1).unwrap().1;
        let click = |app: &mut SymphosApp, pos| {
            workspace_frame(
                app,
                &ctx,
                now,
                vec![egui::Event::PointerMoved(pos), button(pos, true)],
            );
            workspace_frame(app, &ctx, now, vec![button(pos, false)])
        };
        // Clicking the canvas itself selects it, just like clicking its header.
        let out = click(&mut app, second.center());
        assert!(app.pane_highlighted);
        assert_eq!(app.selected_pane, 1);
        assert!(out.shapes.iter().any(|shape| matches!(&shape.shape,
            egui::Shape::Rect(r) if r.rect == first && r.stroke.width == 1.0
                && r.stroke.color == mix(app.theme.panel, app.theme.muted, 0.22))));

        click(&mut app, first.min + Vec2::new(75.0, 20.0));
        assert!(app.pane_highlighted);
        assert_eq!(app.selected_pane, 0);
        // Inspector controls keep the selection while editing this pane.
        let out = workspace_frame(&mut app, &ctx, now, vec![]);
        let appearance = out
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.job.text == "Appearance" => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap();
        click(&mut app, appearance);
        assert!(app.pane_highlighted);
        // Empty footer space also deselects, without closing the inspector.
        let last_tab = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("test-dock-toggle", "Macros"))))
            .unwrap();
        click(
            &mut app,
            Pos2::new(last_tab.right() + 5.0, last_tab.center().y),
        );
        assert!(!app.pane_highlighted);
        assert!(app.sidebar_open);
        app.inspect_panel(0);
        assert!(app.pane_highlighted);
    }

    #[test]
    fn pane_right_click_offers_inspect_first_and_opens_the_clicked_inspector() {
        let mut app = app();
        let ctx = egui::Context::default();
        let layout = app.tiles.clone();
        render(&mut app, &ctx, vec![]);
        render(&mut app, &ctx, vec![]);
        let cell = app.tiles.as_ref().unwrap().geometry(dashboard_rect()).0[1].1;
        let pos = cell.center();
        for pressed in [true, false] {
            render(
                &mut app,
                &ctx,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Secondary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
        let out = render(&mut app, &ctx, vec![]);
        let labels: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => {
                    Some((t.galley.job.text.as_str(), t.pos + t.galley.size() * 0.5))
                }
                _ => None,
            })
            .collect();
        let position = |name| {
            labels
                .iter()
                .find(|(label, _)| *label == name)
                .unwrap_or_else(|| panic!("missing {name}: {labels:?}"))
                .1
        };
        assert!(position("Inspect").y < position("Copy pane").y);
        assert!(position("Reset pane settings").y < position("Close pane").y);
        // Disabled entries, normal entries, and submenu buttons must be flat rows.
        for label in [
            "Inspect",
            "Copy pane",
            "Paste pane",
            "Duplicate pane",
            "Position",
            "Close pane",
        ] {
            let center = position(label);
            assert!(
                !out.shapes.iter().any(|s| matches!(&s.shape,
                egui::Shape::Rect(r) if r.stroke.width > 0.0
                    && r.rect.height() <= 35.0 && r.rect.width() >= 180.0
                    && r.rect.contains(center))),
                "boxed menu row: {label}"
            );
        }
        let submenu_button = position("Position");
        for pressed in [true, false] {
            render(
                &mut app,
                &ctx,
                vec![
                    egui::Event::PointerMoved(submenu_button),
                    button(submenu_button, pressed),
                ],
            );
        }
        let submenu = render(&mut app, &ctx, vec![]);
        for label in ["Left", "Right", "Above", "Below"] {
            let center = submenu
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.job.text == label => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing submenu entry {label}"));
            assert!(
                !submenu.shapes.iter().any(|s| matches!(&s.shape,
                egui::Shape::Rect(r) if r.stroke.width > 0.0
                    && r.rect.height() <= 35.0 && r.rect.width() >= 80.0
                    && r.rect.contains(center))),
                "boxed submenu row: {label}"
            );
        }
        let inspect = position("Inspect");
        render(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(inspect), button(inspect, true)],
        );
        render(&mut app, &ctx, vec![button(inspect, false)]);
        assert!(app.sidebar_open);
        assert_eq!(app.selected_pane, 1);
        assert_eq!(app.tiles, layout);
        assert!(!app.fullscreen);
    }
    #[test]
    fn pane_copy_paste_duplicates_settings_audio_and_mappings_with_distinct_ids_and_undo() {
        use pane_menu::Action as A;
        let mut app = app();
        let ctx = egui::Context::default();
        let frame = AnalysisFrame::default();
        let source = app.panes[0].instance_id().to_owned();
        let input = app
            .signal_ui
            .lock()
            .unwrap()
            .bank
            .add_audio_input()
            .unwrap();
        app.panes[0].audio_input = crate::signals::audio::Connection::Input(input);
        let mut settings = app.panes[0].copy_settings();
        assert!(crate::macros::set(&mut settings, "height", 2.5));
        app.panes[0].paste_settings(&settings);
        app.scene_macros.slots[0] = crate::macros::Slot {
            target: Some(crate::macros::ParameterContext {
                external_id: None,
                pane: source.clone(),
                kind: ModuleKind::Waterfall,
            }),
            parameter: Some(crate::macros::ParameterSpec {
                field: "height".into(),
                label: "Height".into(),
                min: 0.0,
                max: 4.0,
                safe_min: 0.0,
                safe_max: 4.0,
                default: 1.0,
                integer: false,
                logarithmic: false,
                scale: 1.0,
            }),
            ..Default::default()
        };
        app.pane_action(0, A::Copy, &frame);
        app.pane_action(0, A::Duplicate, &frame);
        let new = app.selected_pane;
        assert_eq!(app.open_panes().len(), 5);
        assert_ne!(app.panes[new].instance_id(), source);
        assert_eq!(app.panes[new].copy_settings(), settings);
        assert_eq!(app.panes[new].audio_input, app.panes[0].audio_input);
        let copied_id = app.panes[new].instance_id().to_owned();
        assert!(
            app.scene_macros
                .slots_for(&app.panes[new].target_context())
                .iter()
                .any(|s| s.target.as_ref().is_some_and(|t| t.pane == copied_id))
        );
        assert_eq!(
            app.scene_macros.slots[0].target.as_ref().unwrap().pane,
            source
        );
        assert!(app.workspace(&ctx).validate());
        app.undo_edit(false);
        assert_eq!(app.open_panes().len(), 4);
        app.undo_edit(true);
        assert_eq!(app.open_panes().len(), 5);
        let old = app.panes[1].snapshot();
        app.pane_action(1, A::Paste, &frame);
        assert_eq!(app.panes[1].kind, ModuleKind::Waterfall);
        assert_eq!(app.panes[1].instance_id(), old.instance_id);
        assert_eq!(app.panes[1].copy_settings(), settings);
        assert_eq!(app.panes[1].audio_input, app.panes[0].audio_input);
        app.undo_edit(false);
        assert_eq!(app.panes[1].kind, old.kind);
        app.pane_action(new, A::Close, &frame);
        assert!(app.pane_hidden(new));
        assert!(app.open_panes().contains(&new));
        app.undo_edit(false);
        assert!(!app.pane_hidden(new));
        assert!(app.workspace(&ctx).validate());
    }
    #[test]
    fn pane_positioning_preserves_runtime_and_capacity_limits_do_not_block_replacement() {
        use pane_menu::Action as A;
        let mut app = app();
        let frame = AnalysisFrame::default();
        app.panes[0].toggle_freeze(&frame, Instant::now());
        let mut saved = app.panes[0].snapshot();
        saved.macros.as_mut().unwrap().open = false;
        for edge in [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom] {
            app.pane_action(0, A::Position(edge), &frame);
            assert!(app.panes[0].is_frozen());
            let mut current = app.panes[0].snapshot();
            current.macros.as_mut().unwrap().open = false; // Dock visibility is navigation, not an edit.
            assert_eq!(current, saved);
            assert!(app.tiles.as_ref().unwrap().valid(app.panes.len()));
            app.undo_edit(false);
        }
        app.pane_action(0, A::Swap(1), &frame);
        assert!(app.panes[0].is_frozen());
        app.pane_action(0, A::Copy, &frame);
        while app.open_panes().len() < MAX_PANES {
            app.pane_action(0, A::PasteNew(Edge::Right), &frame);
        }
        app.pane_action(0, A::Duplicate, &frame);
        assert_eq!(app.open_panes().len(), MAX_PANES);
        app.pane_action(1, A::Paste, &frame);
        assert_eq!(app.open_panes().len(), MAX_PANES);
        assert_eq!(app.panes[1].kind, ModuleKind::Waterfall);
    }
    #[test]
    fn secondary_drag_pans_a_3d_pane_without_opening_its_menu() {
        let mut app = app();
        let ctx = egui::Context::default();
        render(&mut app, &ctx, vec![]);
        render(&mut app, &ctx, vec![]);
        let cell = app.tiles.as_ref().unwrap().geometry(dashboard_rect()).0[0].1;
        let start = cell.center();
        let before = app.panes[0].copy_settings();
        let secondary = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Default::default(),
        };
        render(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(start), secondary(start, true)],
        );
        let end = start + Vec2::new(60.0, 30.0);
        render(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
        render(&mut app, &ctx, vec![secondary(end, false)]);
        let out = render(&mut app, &ctx, vec![]);
        assert_ne!(app.panes[0].copy_settings(), before);
        assert!(
            !out.shapes.iter().any(
                |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == "Copy pane")
            )
        );
    }

    #[test]
    fn pane_grip_moves_the_instance_and_close_reflows_to_a_valid_empty_state() {
        let mut app = app();
        let ctx = egui::Context::default();
        render(&mut app, &ctx, vec![]);
        render(&mut app, &ctx, vec![]);
        let selection = app.tiles.as_ref().unwrap().geometry(dashboard_rect()).0[1]
            .1
            .center();
        render(
            &mut app,
            &ctx,
            vec![
                egui::Event::PointerMoved(selection),
                button(selection, true),
            ],
        );
        render(&mut app, &ctx, vec![button(selection, false)]);
        assert_eq!(app.selected_pane, 1);
        assert!(
            !app.sidebar_open,
            "selecting another component must not open a hidden inspector"
        );
        let source = dashboard_rect().min + Vec2::new(17.0, 20.0);
        let cell = app.tiles.as_ref().unwrap().geometry(dashboard_rect()).0[1].1;
        let target = cell.right_center() - Vec2::new(3.0, 0.0);
        render(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(source), button(source, true)],
        );
        render(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(source + Vec2::new(15.0, 0.0))],
        );
        assert!(egui::DragAndDrop::has_payload_of_type::<DragPayload>(&ctx));
        render(&mut app, &ctx, vec![egui::Event::PointerMoved(target)]);
        render(&mut app, &ctx, vec![button(target, false)]);
        assert_eq!(app.open_panes().len(), 4);
        assert!(app.tiles.as_ref().unwrap().valid(app.panes.len()));
        assert_ne!(app.tiles, Some(Tile::default_view()));
        assert_eq!(app.panes[0].kind, ModuleKind::Waterfall);
        for id in app.open_panes() {
            app.close_pane(id);
        }
        assert!(app.canvas_layout().is_none());
        assert_eq!(app.scenes.launcher.as_ref().unwrap().tracks.len(), 4);
        assert!(app.workspace(&ctx).validate());
    }
    #[test]
    fn scene_library_saves_full_setups_and_loads_without_overwriting_project_scenes() {
        use crate::scenes::library::{Command, Selection};
        let mut app = app();
        app.scene_macros.localize(&app.panes, &app.open_panes());
        let dir =
            std::env::temp_dir().join(format!("symphos-scene-library-app-{}", std::process::id()));
        app.storage.dir = dir.clone();
        app.signal_ui
            .lock()
            .unwrap()
            .bank
            .add_source(crate::signals::Input::Lfo)
            .unwrap();
        app.scene_macros.slots[0].name = Some("My macro".into());
        app.scenes.store(app.capture_scene());
        let original = app.scenes.active_scene;
        let expected = serde_json::to_value(app.capture_scene()).unwrap();
        app.scene_library_command(Command::Save("Performance".into(), String::new()));
        assert_eq!(app.scene_library.presets.entries.len(), 1);
        assert_eq!(app.scenes.scenes.len(), 1);
        assert_eq!(app.scenes.active_scene, original);
        let preset = app.scene_library.presets.entries[0].id;
        app.scene_library_command(Command::New);
        assert_eq!(
            app.scenes.active_scene, original,
            "creating a library card does not load it"
        );
        let new = match app.scene_library.selection.unwrap() {
            Selection::Scene(id) => id,
            _ => panic!(),
        };
        app.scene_library.open = true;
        app.scene_library_command(Command::Load(Selection::Scene(new)));
        assert!(!app.scene_library.open, "loading closes Library");
        assert!(app.signal_ui.lock().unwrap().bank.channels.is_empty());
        assert!(app.tiles.is_none());
        app.scene_library_command(Command::Load(Selection::Preset(preset)));
        assert_eq!(app.scenes.scenes.len(), 3);
        assert_eq!(serde_json::to_value(app.capture_scene()).unwrap(), expected);
        assert_eq!(
            serde_json::to_value(
                &app.scenes
                    .scenes
                    .iter()
                    .find(|s| s.id == original)
                    .unwrap()
                    .state
            )
            .unwrap(),
            expected
        );
        let active = app.scenes.active_scene;
        app.scene_library_command(Command::Duplicate(Selection::Scene(original)));
        assert_eq!(
            app.scenes.active_scene, active,
            "duplicating doesn't switch the playing scene"
        );
        app.scene_library_command(Command::Rename(Selection::Preset(preset), "Renamed".into()));
        assert_eq!(
            crate::scenes::library::Presets::load(&dir).unwrap().entries[0].name,
            "Renamed"
        );
        app.scene_library_command(Command::Delete(Selection::Preset(preset)));
        assert!(
            crate::scenes::library::Presets::load(&dir)
                .unwrap()
                .entries
                .is_empty()
        );
        assert_eq!(
            app.scenes.scenes.len(),
            4,
            "deleting a preset never deletes project scenes"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saving_presets_activates_names_tracks_real_edits_and_keeps_every_library_version() {
        use crate::scenes::library::{Command, Presets, Selection};
        let mut app = app();
        app.scene_macros.localize(&app.panes, &app.open_panes());
        let dir = std::env::temp_dir().join(format!(
            "symphos-preset-versions-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        app.storage.dir = dir.clone();
        app.scene_library_command(Command::Save(
            "Velvet Lunar Drift".into(),
            "Artist — First song".into(),
        ));
        let first = app.scene_library.presets.entries[0].id;
        assert_eq!(
            app.scenes.current().unwrap().display_name(),
            "Velvet Lunar Drift"
        );
        assert_eq!(
            app.scenes.current().unwrap().preset.as_ref().unwrap().id,
            first
        );
        app.panes[0].select_section(crate::modules::SettingsSection::Camera);
        app.scene_macros.open = !app.scene_macros.open;
        app.refresh_scene_preset_edited();
        assert!(
            !app.scenes
                .current()
                .unwrap()
                .preset
                .as_ref()
                .unwrap()
                .edited
        );
        app.begin_edit(true);
        app.scene_macros.slots[0].name = Some("Changed brightness".into());
        app.finish_edit();
        assert_eq!(
            app.scenes.current().unwrap().display_name(),
            "Velvet Lunar Drift (edited)"
        );
        app.undo_edit(false);
        assert_eq!(
            app.scenes.current().unwrap().display_name(),
            "Velvet Lunar Drift"
        );
        app.undo_edit(true);
        assert!(
            app.scenes
                .current()
                .unwrap()
                .preset
                .as_ref()
                .unwrap()
                .edited
        );
        app.scene_library_command(Command::Save(
            "Quiet Coral Echo".into(),
            "Second song\nA quieter passage".into(),
        ));
        let second = app.scene_library.presets.entries[1].id;
        assert_ne!(first, second);
        assert_eq!(
            app.scenes.current().unwrap().display_name(),
            "Quiet Coral Echo"
        );
        assert_eq!(
            app.scenes.current().unwrap().preset.as_ref().unwrap().id,
            second
        );
        assert_ne!(
            app.scene_library.presets.entries[0]
                .state
                .macros
                .as_ref()
                .unwrap()
                .slots[0]
                .name,
            app.scene_library.presets.entries[1]
                .state
                .macros
                .as_ref()
                .unwrap()
                .slots[0]
                .name
        );
        let saved = Presets::load(&dir).unwrap();
        assert_eq!(saved.entries.len(), 2);
        assert_eq!(saved.entries[0].note, "Artist — First song");
        assert_eq!(saved.entries[1].note, "Second song\nA quieter passage");
        app.scene_library.open(&app.scenes);
        assert_eq!(app.scene_library.selection, Some(Selection::Preset(second)));
        let book: crate::scenes::Book =
            serde_json::from_slice(&serde_json::to_vec(&app.scenes).unwrap()).unwrap();
        assert_eq!(book.current().unwrap().display_name(), "Quiet Coral Echo");
        assert_eq!(
            book.current().unwrap().note,
            "Second song\nA quieter passage"
        );
        assert_eq!(book.current().unwrap().preset.as_ref().unwrap().id, second);
        app.scene_library_command(Command::Load(Selection::Preset(first)));
        assert_eq!(
            app.scenes.current().unwrap().display_name(),
            "Velvet Lunar Drift"
        );
        assert_eq!(
            app.scene_macros.slots[0].name.as_deref(),
            Some("Peak height")
        );
        assert_eq!(app.scenes.current().unwrap().note, "Artist — First song");
        app.scene_library_command(Command::Save("Soft River Bloom".into(), String::new()));
        assert_eq!(
            Presets::load(&dir).unwrap().entries.len(),
            3,
            "even an unchanged preset saves a new library entry"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn preset_placement_adds_on_double_click_and_replaces_only_the_target_on_center_drop() {
        let mut app = app();
        let kind = ModuleKind::Filament;
        let p = app.storage.instrument_presets(kind, None)[1].clone();
        let PresetContent::Component(settings) = &p.content else {
            unreachable!()
        };
        let n = app.open_panes().len();
        app.manager_actions(vec![workspace_ui::Action::NewPresetPane(p.id.clone())]);
        let first = app.selected_pane;
        assert_eq!(app.open_panes().len(), n + 1);
        assert!(app.panes[first].copy_settings() == **settings);
        app.manager_actions(vec![workspace_ui::Action::NewPresetPane(p.id.clone())]);
        assert_ne!(app.selected_pane, first);
        assert_eq!(app.open_panes().len(), n + 2);
        let target = app.open_panes()[0];
        let channel = app.panes[target].instance_id().to_owned();
        app.place_preset(&p.id, target, Edge::Center);
        assert_eq!(app.panes[target].instance_id(), channel);
        assert_eq!(app.open_panes().len(), n + 2);
        assert!(app.panes[target].copy_settings() == **settings);
        app.place_preset(&p.id, target, Edge::Bottom);
        assert_eq!(app.open_panes().len(), n + 3);
    }

    #[test]
    fn repeated_visual_preset_saves_keep_independent_settings_notes_and_names_on_disk() {
        let mut app = app();
        let dir = std::env::temp_dir().join(format!(
            "symphos-visual-preset-versions-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        app.storage.dir = dir.clone();
        app.panes[0] = ModulePane::new(ModuleKind::Filament);
        app.selected_pane = 0;
        let first_settings = serde_json::to_value(app.panes[0].copy_settings()).unwrap();
        let first_name = crate::scenes::suggest_preset_name(
            app.storage.presets.iter().map(|p| p.name.as_str()),
            None,
        );
        app.manager_actions(vec![workspace_ui::Action::Save(
            first_name.clone(),
            Scope::Component,
            "First song".into(),
        )]);
        let first_id = app.storage.active.clone();
        let mut settings = first_settings.clone();
        settings["Filament"]["twist"] = 2.8.into();
        assert!(app.panes[0].paste_settings(&serde_json::from_value(settings).unwrap()));
        let second_name = crate::scenes::suggest_preset_name(
            app.storage.presets.iter().map(|p| p.name.as_str()),
            Some(&first_name),
        );
        app.manager_actions(vec![workspace_ui::Action::Save(
            second_name.clone(),
            Scope::Component,
            "Second song".into(),
        )]);
        assert_ne!(app.storage.active, first_id);
        assert_ne!(first_name, second_name);
        let saved = Storage::new(dir.clone());
        let presets: Vec<_> = saved.presets.iter().filter(|p| !p.factory()).collect();
        assert_eq!(presets.len(), 2);
        assert_eq!(presets[0].note, "First song");
        assert_eq!(presets[1].note, "Second song");
        if let PresetContent::Component(settings) = &presets[0].content {
            assert_eq!(serde_json::to_value(settings).unwrap(), first_settings);
        } else {
            panic!("component preset");
        }
        if let PresetContent::Component(settings) = &presets[1].content {
            assert!(
                (serde_json::to_value(settings).unwrap()["Filament"]["twist"]
                    .as_f64()
                    .unwrap()
                    - 2.8)
                    .abs()
                    < 0.00001
            );
        } else {
            panic!("component preset");
        }
        let mut legacy = serde_json::to_value(presets[0]).unwrap();
        legacy.as_object_mut().unwrap().remove("note");
        assert!(
            serde_json::from_value::<workspace::Preset>(legacy)
                .unwrap()
                .note
                .is_empty()
        );
        let blocker = dir.join("not-a-directory");
        std::fs::write(&blocker, "retain this file").unwrap();
        app.storage.dir = blocker.clone();
        let active = app.storage.active.clone();
        app.manager_actions(vec![workspace_ui::Action::Save(
            "Failed third save".into(),
            Scope::Component,
            "Keep my note".into(),
        )]);
        assert_eq!(app.storage.active, active);
        assert_eq!(
            app.storage.presets.iter().filter(|p| !p.factory()).count(),
            2
        );
        assert!(app.storage.notice.as_ref().unwrap().contains("save failed"));
        assert_eq!(
            std::fs::read_to_string(blocker).unwrap(),
            "retain this file"
        );
        assert_eq!(
            Storage::new(dir.clone())
                .presets
                .iter()
                .filter(|p| !p.factory())
                .count(),
            2
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn scene_library_write_failure_retains_existing_presets() {
        use crate::scenes::library::Command;
        let mut app = app();
        let path =
            std::env::temp_dir().join(format!("symphos-scene-library-file-{}", std::process::id()));
        std::fs::write(&path, b"not a directory").unwrap();
        app.storage.dir = path.clone();
        app.scenes.store(app.capture_scene());
        let previous_name = app.scenes.current().unwrap().display_name();
        let previous_preset = app.scenes.current().unwrap().preset.clone();
        app.scene_library_command(Command::Save("Cannot save here".into(), String::new()));
        assert!(app.scene_library.presets.entries.is_empty());
        assert_eq!(app.scenes.current().unwrap().display_name(), previous_name);
        assert!(app.scenes.current().unwrap().preset == previous_preset);
        assert!(
            app.scene_library
                .notice
                .as_ref()
                .unwrap()
                .contains("Could not save")
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"not a directory");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn panel_gaps_menu_shortcut_and_recovery_share_a_local_preference() {
        use crate::project_menu::{self, Action as A};
        let mut app = app();
        let ctx = egui::Context::default();
        let scene = serde_json::to_value(app.capture_scene()).unwrap();
        assert!(app.menu_item_state(&ctx, A::PanelGaps).checked);
        let mut output = ctx.run_ui(
            egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::G,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                }],
                ..Default::default()
            },
            |ui| {
                let available: Vec<_> = project_menu::commands()
                    .filter(|c| app.menu_item_state(ui.ctx(), c.action).enabled)
                    .map(|c| c.action)
                    .collect();
                let action = project_menu::take_shortcut(ui.ctx(), |a| available.contains(&a));
                assert_eq!(action, Some(A::PanelGaps));
                app.menu_action(ui.ctx(), action.unwrap());
            },
        );
        output.textures_delta.clear();
        assert!(!app.menu_item_state(&ctx, A::PanelGaps).checked);
        let saved = serde_json::to_value(app.workspace(&ctx)).unwrap();
        let restored: Session = serde_json::from_value(saved.clone()).unwrap();
        assert!(!restored.appearance.show_panel_gaps);
        assert_eq!(serde_json::to_value(app.capture_scene()).unwrap(), scene);
        let mut legacy = saved;
        legacy["appearance"]
            .as_object_mut()
            .unwrap()
            .remove("show_panel_gaps");
        assert!(
            serde_json::from_value::<Session>(legacy)
                .unwrap()
                .appearance
                .show_panel_gaps
        );
        app.menu_action(&ctx, A::PanelGaps);
        assert!(app.appearance.show_panel_gaps);
        app.panel_fullscreen = Some(0);
        app.menu_action(&ctx, A::PanelGaps);
        assert!(
            app.appearance.show_panel_gaps,
            "fullscreen ignores stale gap commands"
        );
    }

    #[test]
    fn scene_morphs_are_undoable_and_survive_project_capture() {
        let mut app = app();
        app.apply_scene(crate::scenes::packs::all()[0].state.clone());
        let original = app.panes[0].copy_settings();
        app.begin_edit(true);
        app.scene_macros.snapshots.morph(0.75, &mut app.panes);
        let changed = app.panes[0].copy_settings();
        assert_ne!(original, changed);
        app.finish_edit();
        app.undo_edit(false);
        assert_eq!(app.panes[0].copy_settings(), original);
        app.undo_edit(true);
        assert_eq!(app.panes[0].copy_settings(), changed);
        let saved = app.capture_scene();
        assert!(saved.validate());
        let restored: crate::project::SceneState =
            serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
        assert_eq!(
            restored.macros.unwrap().snapshots,
            app.scene_macros.snapshots
        );
    }

    #[test]
    fn macro_dock_is_reserved_for_macros_at_every_width() {
        for width in [240.0, 320.0, 480.0, 640.0, 1280.0] {
            let mut app = app();
            let ctx = egui::Context::default();
            apply_style(&ctx, &app.theme);
            let rect = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(width, 380.0));
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        Pos2::ZERO,
                        Vec2::new(width + 40.0, 440.0),
                    )),
                    ..Default::default()
                },
                |ui| app.scene_macro_bar(ui, rect),
            );
            out.textures_delta.clear();
            let labels = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some(t.galley.job.text.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert!(labels.contains(&"Macro 1"));
            for old in [
                "Looks",
                "Capture A",
                "Recall A",
                "Capture B",
                "Recall B",
                "A ↔ B",
            ] {
                assert!(!labels.contains(&old), "found {old} at width {width}");
            }
        }
    }

    #[test]
    fn browser_tracks_pane_gaps_and_dock_insets() {
        let mut app = app();
        app.manager.library_open = true;
        app.scene_macros.open = true;
        let ctx = egui::Context::default();
        let now = Instant::now();
        settle_drawers(&mut app, &ctx, now);
        for (gaps, dock) in [(true, true), (true, false), (false, false), (false, true)] {
            app.scene_macros.open = dock;
            app.appearance.show_panel_gaps = gaps;
            let out = workspace_frame(&mut app, &ctx, now, vec![]);
            let canvas = app.scene_library.canvas.unwrap();
            let bounds = ctx.content_rect();
            let margin = workspace_margin(gaps);
            let browser = Rect::from_min_max(
                Pos2::new(bounds.left() + margin, canvas.top()),
                Pos2::new(
                    canvas.left() - workspace_ui::dock_inset(gaps),
                    bounds.bottom() - crate::global_bar::HEIGHT - workspace_ui::dock_inset(gaps),
                ),
            );
            if !dock {
                assert_eq!(canvas.bottom(), browser.bottom());
            }
            assert!(out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.rect == browser && r.fill == app.theme.navigation)));
            assert_eq!(out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.rect == browser && r.corner_radius == egui::CornerRadius::same(7) && r.stroke.width > 0.0)), gaps);
        }
    }

    #[test]
    fn gapless_drawers_have_full_height_seams_even_on_an_empty_canvas() {
        for empty in [false, true] {
            let mut app = app();
            app.appearance.show_panel_gaps = false;
            app.manager.library_open = true;
            app.sidebar_open = true;
            app.scene_macros.open = true;
            if empty {
                app.tiles = None;
            }
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(2.);
            let now = Instant::now();
            settle_drawers(&mut app, &ctx, now);
            let out = workspace_frame(&mut app, &ctx, now, vec![]);
            let canvas = app.scene_library.canvas.unwrap();
            let bottom = ctx.content_rect().bottom() - crate::global_bar::HEIGHT;
            let seam = |x: f32| {
                out.shapes.iter().any(|shape| {
                    matches!(&shape.shape,
                        egui::Shape::LineSegment { points: [a, b], stroke }
                            if stroke.color == pane_border_color(&app.theme, false)
                                && stroke.width == 0.5 && a.x == b.x && (a.x - x).abs() <= 0.25
                                && a.y == canvas.top() && b.y == bottom
                    )
                })
            };
            assert!(seam(canvas.left()));
            assert_eq!(seam(canvas.right()), !empty);
        }
    }

    #[test]
    fn hidden_panel_gaps_fill_outer_viewport_edges_with_drawers_help_and_docks() {
        for browser in [false, true] {
            for inspector in [false, true] {
                for help in [false, true] {
                    for dock in [None, Some(DockKind::Signals), Some(DockKind::Macros)] {
                        let mut app = app();
                        app.appearance.show_panel_gaps = false;
                        app.manager.library_open = browser;
                        app.sidebar_open = inspector;
                        app.help_open = help;
                        app.scene_macros.open = matches!(dock, Some(DockKind::Macros));
                        app.signal_ui.lock().unwrap().show_signals =
                            matches!(dock, Some(DockKind::Signals));
                        let ctx = egui::Context::default();
                        let now = Instant::now();
                        settle_drawers(&mut app, &ctx, now);
                        let out = workspace_frame(&mut app, &ctx, now, vec![]);
                        let bounds = ctx.content_rect();
                        let canvas = app.scene_library.canvas.unwrap();
                        let browser_bounds = Rect::from_min_max(
                            bounds.min + Vec2::new(0.0, workspace_ui::NAV_HEIGHT),
                            bounds.max,
                        );
                        let left = browser_bounds.left()
                            + if browser {
                                library_width(browser_bounds, inspector, app.library_width)
                            } else {
                                0.0
                            };
                        let content =
                            Rect::from_min_max(Pos2::new(left, browser_bounds.top()), bounds.max);
                        let mut expected = workspace_layout_animated(
                            content,
                            if inspector { 1.0 } else { 0.0 },
                            help,
                            app.sidebar_width,
                            false,
                        );
                        assert_eq!(canvas.left(), left);
                        assert_eq!(canvas.top(), bounds.top() + workspace_ui::NAV_HEIGHT);
                        assert_eq!(
                            canvas.right(),
                            expected.sidebar.map_or(bounds.right(), |r| r.left())
                        );
                        if dock.is_some() {
                            let dock = dock_performance(&mut expected, app.dock_height, false);
                            assert_eq!(
                                canvas.bottom(),
                                dock.top(),
                                "viewport meets the visible dock frame"
                            );
                            assert!(
                                out.shapes.iter().any(|shape| matches!(&shape.shape,
                                    egui::Shape::Rect(r) if r.rect == dock
                                        && r.corner_radius == egui::CornerRadius::ZERO
                                        && r.fill != Color32::TRANSPARENT
                                )),
                                "gapless dock frame must fill {dock:?} with square corners"
                            );
                        } else {
                            assert_eq!(
                                canvas.bottom(),
                                expected
                                    .help
                                    .map_or(bounds.bottom() - crate::global_bar::HEIGHT, |r| r
                                        .top())
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn hidden_panel_gaps_keep_outer_drawer_and_dock_resize_targets() {
        for target in ["browser", "inspector", "signals", "macros"] {
            let mut app = app();
            app.appearance.show_panel_gaps = false;
            app.manager.library_open = target == "browser";
            app.sidebar_open = target == "inspector";
            app.signal_ui.lock().unwrap().show_signals = target == "signals";
            app.scene_macros.open = target == "macros";
            let ctx = egui::Context::default();
            let now = Instant::now();
            settle_drawers(&mut app, &ctx, now);
            let canvas = app.scene_library.canvas.unwrap();
            let (pos, delta, cursor) = match target {
                "browser" => (
                    canvas.left_center(),
                    Vec2::new(24.0, 0.0),
                    egui::CursorIcon::ResizeHorizontal,
                ),
                "inspector" => (
                    canvas.right_center(),
                    Vec2::new(-24.0, 0.0),
                    egui::CursorIcon::ResizeHorizontal,
                ),
                _ => (
                    canvas.center_bottom(),
                    Vec2::new(0.0, -24.0),
                    egui::CursorIcon::ResizeVertical,
                ),
            };
            let before = match target {
                "browser" => app.library_width,
                "inspector" => app.sidebar_width,
                _ => app.dock_height,
            };
            let out = workspace_frame(&mut app, &ctx, now, vec![egui::Event::PointerMoved(pos)]);
            assert_eq!(out.platform_output.cursor_icon, cursor, "hover {target}");
            workspace_frame(&mut app, &ctx, now, vec![button(pos, true)]);
            let out = workspace_frame(
                &mut app,
                &ctx,
                now,
                vec![egui::Event::PointerMoved(pos + delta)],
            );
            assert_eq!(out.platform_output.cursor_icon, cursor, "drag {target}");
            workspace_frame(&mut app, &ctx, now, vec![button(pos + delta, false)]);
            let after = match target {
                "browser" => app.library_width,
                "inspector" => app.sidebar_width,
                _ => app.dock_height,
            };
            assert!(
                after > before,
                "drag must resize {target}: {before} -> {after}"
            );
        }
    }

    #[test]
    fn gapless_pane_seams_use_one_pixel_per_split() {
        let rect = dashboard_rect();
        for scale in [1.0, 1.5, 2.0] {
            let mut app = app();
            app.appearance.show_panel_gaps = false;
            app.pane_highlighted = false;
            let tree = Tile::split(
                Axis::Horizontal,
                0.53,
                Tile::split(Axis::Vertical, 0.6, Tile::Pane(0), Tile::Pane(1)),
                Tile::split(Axis::Vertical, 0.42, Tile::Pane(2), Tile::Pane(3)),
            );
            let (leaves, splits) = tree.geometry_with_gaps(rect, false);
            app.tiles = Some(tree);
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(scale);
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                app.dashboard(ui, rect, &AnalysisFrame::default());
            });
            out.textures_delta.clear();
            let color = pane_border_color(&app.theme, false);
            let seams: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::LineSegment { points, stroke } if stroke.color == color => {
                        assert!((stroke.width * scale - 1.0).abs() < 0.001);
                        Some(points)
                    }
                    egui::Shape::Rect(r)
                        if r.stroke.color == color
                            && leaves.iter().any(|(_, rect)| *rect == r.rect) =>
                    {
                        panic!("touching panes must not draw individual borders");
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(seams.len(), splits.len());
            for (line, split) in seams.into_iter().zip(splits) {
                let pixels = match split.axis {
                    Axis::Horizontal => {
                        assert_eq!(line[0].x, line[1].x);
                        assert!((line[0].x - split.handle.center().x).abs() <= 0.51 / scale);
                        line[0].x * scale
                    }
                    Axis::Vertical => {
                        assert_eq!(line[0].y, line[1].y);
                        assert!((line[0].y - split.handle.center().y).abs() <= 0.51 / scale);
                        line[0].y * scale
                    }
                };
                assert!((pixels.fract() - 0.5).abs() < 0.001);
            }
        }
    }

    #[test]
    fn hidden_panel_gaps_keep_resize_cursors_and_dragging() {
        for axis in [Axis::Horizontal, Axis::Vertical] {
            let mut app = app();
            app.appearance.show_panel_gaps = false;
            app.tiles = Some(Tile::split(axis, 0.4, Tile::Pane(0), Tile::Pane(1)));
            let ctx = egui::Context::default();
            let now = Instant::now();
            settle_drawers(&mut app, &ctx, now);
            let canvas = app.scene_library.canvas.unwrap();
            let (_, dividers) = app
                .tiles
                .as_ref()
                .unwrap()
                .geometry_with_gaps(canvas, false);
            let pos = dividers[0].handle.center();
            let expected = if axis == Axis::Horizontal {
                egui::CursorIcon::ResizeHorizontal
            } else {
                egui::CursorIcon::ResizeVertical
            };
            let out = workspace_frame(&mut app, &ctx, now, vec![egui::Event::PointerMoved(pos)]);
            assert_eq!(out.platform_output.cursor_icon, expected);
            workspace_frame(&mut app, &ctx, now, vec![button(pos, true)]);
            let delta = if axis == Axis::Horizontal {
                Vec2::new(30.0, 0.0)
            } else {
                Vec2::new(0.0, 30.0)
            };
            let out = workspace_frame(
                &mut app,
                &ctx,
                now,
                vec![egui::Event::PointerMoved(pos + delta)],
            );
            assert_eq!(out.platform_output.cursor_icon, expected);
            let Tile::Split { fraction, .. } = app.tiles.as_ref().unwrap() else {
                panic!()
            };
            assert!(*fraction > 0.4, "shared-edge gesture must resize the split");
            workspace_frame(&mut app, &ctx, now, vec![button(pos + delta, false)]);
        }
    }

    #[test]
    fn menu_docks_have_checked_states_and_preserve_scene_and_component_selection() {
        use crate::project_menu::Action as A;
        let mut app = app();
        let ctx = egui::Context::default();
        let ids = app.open_panes();
        let selected = app.selected_pane;
        app.scene_macros.open = false;
        app.menu_action(&ctx, A::Signals);
        assert!(app.menu_item_state(&ctx, A::Signals).checked);
        assert!(!app.menu_item_state(&ctx, A::Macros).checked);
        app.menu_action(&ctx, A::Macros);
        assert!(app.scene_macros.open);
        assert!(!app.signal_ui.lock().unwrap().show_signals);
        assert!(app.menu_item_state(&ctx, A::Macros).checked);
        app.menu_action(&ctx, A::Components);
        app.menu_action(&ctx, A::Inspector);
        app.menu_action(&ctx, A::Info);
        assert!(app.menu_item_state(&ctx, A::Components).checked);
        assert!(app.menu_item_state(&ctx, A::Inspector).checked);
        assert!(app.menu_item_state(&ctx, A::Info).checked);
        assert_eq!(app.open_panes(), ids);
        assert_eq!(app.selected_pane, selected);
        app.menu_action(&ctx, A::PanelFullscreen);
        assert!(app.menu_item_state(&ctx, A::PanelFullscreen).checked);
        assert!(!app.menu_item_state(&ctx, A::Signals).enabled);
        app.menu_action(&ctx, A::Signals); // stale commands must be ignored
        assert!(!app.signal_ui.lock().unwrap().show_signals);
        app.menu_action(&ctx, A::PanelFullscreen);
        assert!(app.panel_fullscreen.is_none());
        assert_eq!(app.open_panes(), ids);
    }

    #[test]
    fn menu_creation_and_scene_commands_keep_signals_explicit_and_use_existing_dialogs() {
        use crate::project_menu::Action as A;
        let mut app = app();
        let ctx = egui::Context::default();
        app.scenes.store(app.capture_scene());
        assert!(!app.menu_item_state(&ctx, A::DeleteScene).enabled);
        let count = app.open_panes().len();
        app.menu_action(&ctx, A::Add(ModuleKind::Orbital));
        assert_eq!(app.open_panes().len(), count + 1);
        assert_eq!(app.panes[app.selected_pane].kind, ModuleKind::Orbital);
        assert!(app.signal_ui.lock().unwrap().bank.channels.is_empty());
        app.menu_action(&ctx, A::Signal(crate::signals::Method::Midi));
        assert!(app.inspecting_signal && app.sidebar_open);
        assert_eq!(
            app.signal_ui.lock().unwrap().bank.channels[0].input,
            crate::signals::Input::Midi
        );
        let source_id = app.signal_ui.lock().unwrap().selected.unwrap();
        app.menu_action(&ctx, A::DuplicateScene);
        assert_eq!(app.scenes.scenes.len(), 2);
        assert_eq!(app.signal_ui.lock().unwrap().selected, Some(source_id));
        let duplicate = app.scenes.active_scene;
        app.menu_action(&ctx, A::PreviousScene);
        assert_ne!(app.scenes.active_scene, duplicate);
        app.menu_action(&ctx, A::NextScene);
        assert_eq!(app.scenes.active_scene, duplicate);
        app.menu_action(&ctx, A::DeleteScene);
        assert!(!app.scene_browser.dialog_open());
        assert_eq!(app.scenes.scenes.len(), 1);
        assert_ne!(app.scenes.active_scene, duplicate);
        assert!(!app.menu_item_state(&ctx, A::DeleteScene).enabled);
        assert!(app.menu_item_state(&ctx, A::DuplicateScene).enabled);
    }

    #[test]
    fn menu_availability_respects_settings_text_entry_and_component_clipboard_type() {
        use crate::project_menu::Action as A;
        let mut app = app();
        let ctx = egui::Context::default();
        assert!(!app.menu_item_state(&ctx, A::PasteSettings).enabled);
        app.menu_action(&ctx, A::CopySettings);
        assert!(app.menu_item_state(&ctx, A::PasteSettings).enabled);
        app.selected_pane = 1;
        assert!(!app.menu_item_state(&ctx, A::PasteSettings).enabled);
        app.menu_action(&ctx, A::MidiSettings);
        assert!(app.settings_window.open);
        assert_eq!(app.settings_window.category, settings::Category::Midi);
        assert!(!app.menu_item_state(&ctx, A::NewScene).enabled);
        let count = app.open_panes().len();
        app.menu_action(&ctx, A::Add(ModuleKind::Sphere));
        assert_eq!(app.open_panes().len(), count);
        app.menu_action(&ctx, A::AudioSettings);
        assert_eq!(app.settings_window.category, settings::Category::Audio);
        app.settings_window.open = false;
        let mut text = String::from("test");
        let mut output = ctx.run_ui(Default::default(), |ui| {
            ui.text_edit_singleline(&mut text).request_focus();
        });
        output.textures_delta.clear();
        assert!(app.menu_item_state(&ctx, A::Copy).enabled);
        assert!(!app.menu_item_state(&ctx, A::CloseComponent).enabled);
        app.menu_action(&ctx, A::CloseComponent);
        assert_eq!(app.open_panes().len(), count);
        ctx.memory_mut(|m| m.surrender_focus(m.focused().unwrap()));
        for id in app.open_panes() {
            app.remove_instrument(id);
        }
        assert!(!app.menu_item_state(&ctx, A::CopySettings).enabled);
        assert!(!app.menu_item_state(&ctx, A::PanelFullscreen).enabled);
        assert!(
            app.menu_item_state(&ctx, A::Add(ModuleKind::Sphere))
                .enabled
        );
    }
}

fn settings_header(
    ui: &mut egui::Ui,
    kind: ModuleKind,
    name: &str,
    metadata: &str,
) -> egui::Response {
    workspace_ui::sidebar_header(
        ui,
        kind.icon(),
        name,
        kind.subtitle(),
        metadata,
        "Close the component inspector. Right-click a pane and choose Inspect, or use the top navigation toggle to reopen it.",
    )
}

fn settings_scroll_area(pane_index: usize, pane: &ModulePane) -> egui::ScrollArea {
    // Each pane and module keeps its own scroll position across close and resize.
    egui::ScrollArea::vertical()
        .id_salt((
            "module-settings",
            pane_index,
            pane.kind.label(),
            pane.active_section().title(),
        ))
        .auto_shrink([false, false])
}

struct WorkspaceLayout {
    dashboard: Rect,
    sidebar: Option<Rect>,
    help: Option<Rect>,
}

fn dock_toggle(
    ui: &mut egui::Ui,
    open: bool,
    label: &str,
    description: &str,
    width: f32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(width, crate::global_bar::DOCK_CONTROL_HEIGHT),
        Sense::click(),
    );
    let accent = ui.visuals().selection.stroke.color;
    let color = if open {
        ui.visuals().text_color()
    } else {
        ui.visuals()
            .text_color()
            .gamma_multiply(if response.hovered() { 0.95 } else { 0.64 })
    };
    if open || response.hovered() {
        let base = ui.visuals().panel_fill;
        ui.painter().rect_filled(
            rect.shrink2(Vec2::new(1.0, 0.0)),
            0.0,
            if open {
                mix(base, Color32::BLACK, 0.42)
            } else {
                mix(base, ui.visuals().text_color(), 0.035)
            },
        );
    }
    if open {
        ui.painter().rect_filled(
            Rect::from_min_max(
                Pos2::new(rect.left() + 1.0, rect.bottom() - 2.0),
                Pos2::new(rect.right() - 1.0, rect.bottom()),
            ),
            0.0,
            accent,
        );
    }
    let icon = match label {
        "Session" => icons::Icon::GridView,
        "Signals" => icons::Icon::Levels,
        _ => icons::Icon::Knob,
    };
    let galley = egui::WidgetText::from(RichText::new(label).color(color).size(11.0)).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        (width - 4.0).max(0.0),
        egui::TextStyle::Button,
    );
    let center = rect.center();
    let icon_center = Pos2::new(center.x, rect.top() + 23.);
    icons::paint_dock_icon(
        ui,
        Rect::from_center_size(icon_center, Vec2::splat(26.0)),
        icon,
        color,
    );
    ui.painter_at(rect).galley(
        Pos2::new(
            center.x - galley.size().x * 0.5,
            rect.bottom() - galley.size().y - 11.0,
        ),
        galley,
        color,
    );
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .help_text(crate::shortcuts::platform_label(description));
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, open, label));
    #[cfg(test)]
    ui.data_mut(|data| data.insert_temp(egui::Id::new(("test-dock-toggle", label)), response.rect));
    response
}

fn audio_source_picker(
    ui: &mut egui::Ui,
    sources: &[AudioSource],
    selected_node: Option<&str>,
    width: f32,
) -> (egui::Response, Option<AudioSource>) {
    let selected = sources
        .iter()
        .find(|source| Some(source.node_name.as_str()) == selected_node);
    let label = selected.map_or_else(
        || {
            if selected_node.is_some() {
                "Source unavailable"
            } else if sources.is_empty() {
                "Looking for outputs…"
            } else {
                "Select an audio source…"
            }
        },
        |source| source.display_name.as_str(),
    );
    let mut choice = None;
    let response = ui.scope(|ui| {
        // ComboBox::width is a minimum, not a maximum. Constrain the child UI
        // so long selected names truncate instead of moving the settings button.
        let width = width.min(ui.available_width()).max(1.0);
        ui.set_width(width);
        crate::dropdown::ComboBox::from_id_salt("audio-source")
            .control_height(26.0)
            .width(width).height(300.0).truncate().selected_text(label)
            .show_ui(ui, |ui| {
                ui.set_width(360.0);
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                if sources.is_empty() { ui.label("No audio sources available. Devices appear here automatically."); }
                for source in sources {
                    ui.push_id(&source.node_name, |ui| {
                        let selected = Some(source.node_name.as_str()) == selected_node;
                        let text = format!("{}  {}", source.kind.label(), source.display_name);
                        if ui.add(egui::Button::selectable(selected, text).wrap())
                            .help_text_with(|| format!("Analyze {}: {}. Choosing a different source clears the displayed histories.", source.kind.label(), source.display_name)).clicked() {
                            choice = Some(source.clone());
                            ui.close();
                        }
                    });
                }
            }).response
    }).inner.help_text_with(|| format!("Audio source: {label}. Available devices update automatically. Speakers/system output is selected automatically on startup. Choose another output or microphone here; your choice is kept for this session."));
    (response, choice)
}

fn default_output_source<'a>(
    sources: &'a [AudioSource],
    selected_node: Option<&str>,
    manually_selected: bool,
) -> Option<&'a AudioSource> {
    if manually_selected {
        return None;
    }
    sources
        .iter()
        .filter(|source| source.kind == SourceKind::SystemOutput)
        .min_by_key(|source| {
            let speakers = source.display_name.to_lowercase().contains("speaker")
                || source.node_name.to_lowercase().contains("speaker");
            (!speakers, &source.node_name)
        })
        .filter(|source| Some(source.node_name.as_str()) != selected_node)
}

fn workspace_margin(show_gaps: bool) -> f32 {
    if show_gaps { 12.0 } else { 0.0 }
}

fn library_width(bounds: Rect, inspector_open: bool, requested: f32) -> f32 {
    // The inspector can compact itself as the browser grows. Reserve its minimum
    // width plus useful canvas space before allowing the browser to expand.
    let inspector = if inspector_open {
        DEFAULT_SETTINGS_WIDTH + 10.0
    } else {
        12.0
    };
    let maximum = (bounds.width() - 12.0 - inspector - 540.0).clamp(292., 640.0);
    requested.clamp(292., maximum)
}

fn resize_library(
    ui: &mut egui::Ui,
    bounds: Rect,
    inspector_open: bool,
    width: &mut f32,
    show_gaps: bool,
) {
    let edge = bounds.left() + library_width(bounds, inspector_open, *width);
    let center = edge + workspace_ui::dock_inset(show_gaps) * 0.5;
    let handle = Rect::from_min_max(
        Pos2::new(center - 4.0, bounds.top()),
        Pos2::new(center + 4.0, bounds.bottom()),
    );
    let response = ui
        .interact(
            handle,
            ui.id().with("library-resize"),
            Sense::click_and_drag(),
        )
        .on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal)
        .help_text(
            "Drag to resize the component browser. Double-click to restore the compact width.",
        );
    if response.double_clicked() {
        *width = workspace_ui::LIBRARY_WIDTH;
    } else if response.dragged() {
        *width = library_width(
            bounds,
            inspector_open,
            library_width(bounds, inspector_open, *width) + response.drag_delta().x,
        );
    }
    if response.hovered() || response.dragged() {
        paint_resize_divider(ui, handle, Axis::Horizontal, ui.visuals().selection.bg_fill);
    }
}

fn settings_width(content: Rect, requested: f32) -> f32 {
    // Preserve enough space for useful plots even at the minimum window size.
    let maximum = (content.width() - 10.0 - 540.0).clamp(DEFAULT_SETTINGS_WIDTH, 440.0);
    requested.clamp(DEFAULT_SETTINGS_WIDTH, maximum)
}

fn resize_settings(
    ui: &mut egui::Ui,
    content: Rect,
    open: bool,
    help_open: bool,
    width: &mut f32,
    show_gaps: bool,
) {
    let layout = workspace_layout_animated(
        content,
        if open { 1.0 } else { 0.0 },
        help_open,
        *width,
        show_gaps,
    );
    let Some(sidebar) = layout.sidebar else {
        return;
    };
    let center = sidebar.left() - if show_gaps { 5.0 } else { 0.0 };
    let handle = Rect::from_min_max(
        Pos2::new(center - 4.0, sidebar.top()),
        Pos2::new(center + 4.0, sidebar.bottom()),
    );
    let response = ui
        .interact(
            handle,
            ui.id().with("settings-resize"),
            Sense::click_and_drag(),
        )
        .on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal)
        .help_text("Drag to resize module settings. Double-click to restore the compact width.");
    if response.double_clicked() {
        *width = DEFAULT_SETTINGS_WIDTH;
    } else if response.dragged() {
        *width = settings_width(
            content,
            settings_width(content, *width) - response.drag_delta().x,
        );
    }
    if response.hovered() || response.dragged() {
        paint_resize_divider(ui, handle, Axis::Horizontal, ui.visuals().selection.bg_fill);
    }
}

fn drawer_openness(ctx: &egui::Context, name: &str, open: bool) -> f32 {
    // Symmetric easing keeps rapid reversals continuous. egui starts restored
    // drawers at their saved endpoint and requests repaint only while moving.
    ctx.animate_bool_with_time_and_easing(
        egui::Id::new(("workspace-drawer", name)),
        open,
        DRAWER_ANIMATION_SECONDS,
        |t| t * t * (3.0 - 2.0 * t),
    )
}

fn drawer_dashboard_right(
    content: Rect,
    requested_width: f32,
    openness: f32,
    show_gaps: bool,
) -> f32 {
    egui::lerp(
        (content.right() - workspace_margin(show_gaps))
            ..=(content.right()
                - settings_width(content, requested_width)
                - if show_gaps { 10.0 } else { 0.0 }),
        openness,
    )
}

#[cfg(test)]
fn workspace_layout(
    content: Rect,
    sidebar_open: bool,
    help_open: bool,
    requested_width: f32,
) -> WorkspaceLayout {
    workspace_layout_animated(
        content,
        if sidebar_open { 1.0 } else { 0.0 },
        help_open,
        requested_width,
        true,
    )
}

fn workspace_layout_animated(
    content: Rect,
    inspector_openness: f32,
    help_open: bool,
    requested_width: f32,
    show_gaps: bool,
) -> WorkspaceLayout {
    let settings_width = settings_width(content, requested_width);
    let sidebar = (inspector_openness > 0.0).then(|| {
        Rect::from_min_max(
            Pos2::new(content.right() - settings_width, content.top()),
            content.right_bottom() - Vec2::new(0.0, crate::global_bar::HEIGHT),
        )
        .translate(Vec2::new(settings_width * (1.0 - inspector_openness), 0.0))
    });
    let mut dashboard = Rect::from_min_max(
        content.min + Vec2::Y * workspace_margin(show_gaps),
        Pos2::new(
            drawer_dashboard_right(content, requested_width, inspector_openness, show_gaps),
            content.bottom() - crate::global_bar::HEIGHT,
        ),
    );
    let help = help_open.then(|| {
        Rect::from_min_max(
            Pos2::new(content.left(), dashboard.bottom() - 160.0),
            dashboard.right_bottom(),
        )
    });
    if let Some(help) = help {
        dashboard.max.y = help.top() - if show_gaps { 10.0 } else { 0.0 };
    }
    WorkspaceLayout {
        dashboard,
        sidebar,
        help,
    }
}

#[derive(Clone, Copy)]
enum DockKind {
    Session,
    Signals,
    Macros,
}
impl DockKind {
    fn id(self) -> &'static str {
        match self {
            Self::Session => "session-resize",
            Self::Signals => "signals-resize",
            Self::Macros => "macros-resize",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Session => "Session",
            Self::Signals => "Signals",
            Self::Macros => "Macros",
        }
    }
}

const MIN_PERFORMANCE_DOCK_HEIGHT: f32 = 256.0;

fn max_dock_height(layout: &WorkspaceLayout) -> f32 {
    let bottom = layout
        .help
        .map_or(layout.dashboard.bottom(), |r| r.bottom());
    (bottom - layout.dashboard.top() - 106.0).clamp(30.0, 1000.0)
}

/// Center the resize guide between the canvas and the visible dock edge.
fn resize_performance_dock(
    ui: &mut egui::Ui,
    layout: &mut WorkspaceLayout,
    requested: &mut f32,
    kind: DockKind,
    theme: &AppTheme,
    show_gaps: bool,
) -> Rect {
    let bottom = layout
        .help
        .map_or(layout.dashboard.bottom(), |r| r.bottom());
    let maximum = max_dock_height(layout);
    let minimum = MIN_PERFORMANCE_DOCK_HEIGHT.min(maximum);
    let id = egui::Id::new(kind.id());
    let height = requested.clamp(minimum, maximum);
    let drag_id = id.with("origin");
    let mut display_height = height;
    // egui resolves input against the previous frame. Apply it before registering
    // the next hit target so the grip stays on the visible divider as it moves.
    if let Some(response) = ui.ctx().read_response(id) {
        if response.drag_started()
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
        {
            ui.data_mut(|d| d.insert_temp(drag_id, (height, origin.y)));
        }
        let drag_origin = ui.data(|d| d.get_temp::<(f32, f32)>(drag_id));
        if response.double_clicked() {
            *requested = workspace::default_macros_height();
            display_height = requested.clamp(minimum, maximum);
        } else if (response.dragged() || response.drag_stopped())
            && let Some((start_height, start_y)) = drag_origin
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let dragged_height = start_height - (pointer.y - start_y);
            display_height = dragged_height.clamp(minimum, maximum);
            if response.drag_stopped() {
                *requested = display_height.max(MIN_PERFORMANCE_DOCK_HEIGHT);
            } else if display_height != dragged_height {
                // Keep the grip responsive when the pointer reverses at a limit.
                ui.data_mut(|d| d.insert_temp(drag_id, (display_height, pointer.y)));
            }
        }
        if response.drag_stopped() {
            ui.data_mut(|d| d.remove::<(f32, f32)>(drag_id));
        }
    }
    let center = bottom - display_height + if show_gaps { 1.0 } else { 0.0 };
    let grip = Rect::from_min_max(
        Pos2::new(layout.dashboard.left(), center - 4.0),
        Pos2::new(layout.dashboard.right(), center + 4.0),
    );
    let response = ui
        .interact(grip, id, Sense::click_and_drag())
        .on_hover_and_drag_cursor(egui::CursorIcon::ResizeVertical)
        .help_text(format!(
            "Drag to resize {} · double-click to reset",
            kind.label()
        ));
    let dock = dock_performance(layout, display_height, show_gaps);
    if response.hovered() || response.dragged() {
        let gap = Rect::from_min_max(
            Pos2::new(layout.dashboard.left(), layout.dashboard.bottom()),
            Pos2::new(
                layout.dashboard.right(),
                dock.top() + workspace_ui::dock_inset(show_gaps),
            ),
        );
        paint_resize_divider(ui, gap, Axis::Vertical, theme.muted.gamma_multiply(0.8));
    }
    dock
}

fn paint_pane_frame(ui: &egui::Ui, rect: Rect, theme: &AppTheme, selected: bool) {
    workspace_ui::rounded_content_corners(ui, rect, 7.0, theme.background);
    ui.painter_at(rect).rect_stroke(
        rect,
        7.0,
        Stroke::new(1.0, pane_border_color(theme, selected)),
        egui::StrokeKind::Inside,
    );
}

fn pane_border_color(theme: &AppTheme, selected: bool) -> Color32 {
    let border = mix(theme.panel, theme.muted, 0.22);
    if selected {
        mix(border, theme.accent, 0.18)
    } else {
        border
    }
}

fn paint_pane_divider(
    ui: &egui::Ui,
    divider: &workspace::Divider,
    selected: Option<Rect>,
    theme: &AppTheme,
) {
    let line = divider.handle;
    let neutral = pane_border_color(theme, false);
    if let Some(cell) = selected {
        let edge = line.intersect(cell);
        let (overlap, touches) = match divider.axis {
            Axis::Horizontal => (edge.height(), edge.width() == 0.0),
            Axis::Vertical => (edge.width(), edge.height() == 0.0),
        };
        if touches && overlap > 0.0 {
            // A split may run alongside only part of the selected pane.
            if edge.min != line.min {
                paint_resize_divider(
                    ui,
                    Rect::from_min_max(line.min, edge.min),
                    divider.axis,
                    neutral,
                );
            }
            paint_resize_divider(ui, edge, divider.axis, pane_border_color(theme, true));
            if edge.max != line.max {
                paint_resize_divider(
                    ui,
                    Rect::from_min_max(edge.max, line.max),
                    divider.axis,
                    neutral,
                );
            }
            return;
        }
    }
    paint_resize_divider(ui, line, divider.axis, neutral);
}

fn paint_resize_divider(ui: &egui::Ui, gap: Rect, axis: Axis, color: Color32) {
    let scale = ui.ctx().pixels_per_point();
    let center_pixel = |v: f32| ((v * scale - 0.5).round() + 0.5) / scale;
    let stroke = Stroke::new(1.0 / scale, color);
    if axis == Axis::Horizontal {
        ui.painter()
            .vline(center_pixel(gap.center().x), gap.y_range(), stroke);
    } else {
        ui.painter()
            .hline(gap.x_range(), center_pixel(gap.center().y), stroke);
    }
}

fn dock_performance(layout: &mut WorkspaceLayout, requested_height: f32, show_gaps: bool) -> Rect {
    let bottom = layout
        .help
        .map_or(layout.dashboard.bottom(), |r| r.bottom());
    let height = requested_height.min((bottom - layout.dashboard.top() - 100.0).max(30.0));
    let mut rect = Rect::from_min_max(
        Pos2::new(layout.dashboard.left(), bottom - height),
        Pos2::new(layout.dashboard.right(), bottom),
    );
    let inset = workspace_ui::dock_inset(show_gaps);
    layout.dashboard.max.y = rect.top() - if show_gaps { 6.0 } else { 0.0 };
    if let Some(help) = &mut layout.help {
        *help = Rect::from_min_max(
            Pos2::new(rect.left(), rect.top() + inset),
            Pos2::new(
                rect.left() + DEFAULT_SETTINGS_WIDTH.min(rect.width()),
                rect.bottom() - inset,
            ),
        );
        rect.min.x = help.right() + if show_gaps { 10.0 } else { 0.0 };
    }
    rect
}

fn apply_style(context: &egui::Context, theme: &AppTheme) {
    let mut visuals = if theme.dark_mode {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let border = mix(theme.card, theme.muted, 0.4);
    let selected_text = contrasting_color(theme.accent, theme.foreground, theme.background);
    // Widget foregrounds supply normal text; selected buttons may use contrasting text.
    visuals.override_text_color = None;
    visuals.weak_text_color = Some(theme.muted);
    visuals.panel_fill = theme.background;
    visuals.window_fill = theme.card;
    visuals.window_stroke = Stroke::new(1.0, border);
    visuals.window_corner_radius = egui::CornerRadius::same(8);
    visuals.menu_corner_radius = egui::CornerRadius::same(3);
    visuals.extreme_bg_color = theme.background;
    visuals.faint_bg_color = theme.card;
    visuals.code_bg_color = theme.card;
    visuals.hyperlink_color = theme.accent;
    visuals.warn_fg_color = theme.warning;
    visuals.error_fg_color = theme.error;
    visuals.selection.bg_fill = theme.accent;
    visuals.selection.stroke = Stroke::new(1.0, selected_text);
    visuals.text_cursor.stroke.color = theme.accent;
    visuals.widgets.noninteractive.bg_fill = theme.card;
    visuals.widgets.noninteractive.weak_bg_fill = theme.card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, theme.foreground);
    visuals.widgets.inactive.bg_fill = theme.card;
    visuals.widgets.inactive.weak_bg_fill = theme.card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, theme.foreground);
    visuals.widgets.hovered.bg_fill = theme.selection;
    visuals.widgets.hovered.weak_bg_fill = theme.selection;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, theme.accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, theme.foreground);
    visuals.widgets.active.bg_fill = mix(theme.selection, theme.accent, 0.35);
    visuals.widgets.active.weak_bg_fill = visuals.widgets.active.bg_fill;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, theme.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, theme.foreground);
    visuals.widgets.open = visuals.widgets.active;
    context.set_visuals(visuals);
    context.style_mut_of(egui::Theme::Dark, |style| {
        help::suppress_tooltips(style);
        style.spacing.item_spacing = Vec2::new(10.0, 9.0);
        style.spacing.button_padding = Vec2::new(12.0, 8.0);
        style.spacing.menu_margin = egui::Margin::same(3);
        style.spacing.interact_size.y = 32.0;
        style.compact_menu_style = true;
        style
            .text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(15.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(15.0));
        style
            .text_styles
            .insert(egui::TextStyle::Small, FontId::proportional(13.0));
    });
    context.style_mut_of(egui::Theme::Light, |style| {
        help::suppress_tooltips(style);
        style.spacing.item_spacing = Vec2::new(10.0, 9.0);
        style.spacing.button_padding = Vec2::new(12.0, 8.0);
        style.spacing.menu_margin = egui::Margin::same(3);
        style.spacing.interact_size.y = 32.0;
        style.compact_menu_style = true;
        style
            .text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(15.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(15.0));
        style
            .text_styles
            .insert(egui::TextStyle::Small, FontId::proportional(13.0));
    });
}

fn contrasting_color(background: Color32, a: Color32, b: Color32) -> Color32 {
    let brightness = |color: Color32| {
        0.2126 * color.r() as f32 + 0.7152 * color.g() as f32 + 0.0722 * color.b() as f32
    };
    if (brightness(a) - brightness(background)).abs()
        >= (brightness(b) - brightness(background)).abs()
    {
        a
    } else {
        b
    }
}

fn panel(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    theme: &AppTheme,
    body: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(theme.panel)
        .corner_radius(10)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(title)
                        .small()
                        .strong()
                        .color(theme.foreground),
                );
                ui.label(RichText::new(subtitle).small().color(theme.muted));
            });
            ui.add_space(8.0);
            body(ui);
        });
}

fn raw_inspector(ui: &mut egui::Ui, frame: &AnalysisFrame, theme: &AppTheme) {
    panel(
        ui,
        "RAW FFT BINS",
        "Linear frequency resolution",
        theme,
        |ui| {
            egui::ScrollArea::vertical()
                .max_height(260.0)
                .show(ui, |ui| {
                    egui::Grid::new("raw-bins")
                        .striped(true)
                        .num_columns(4)
                        .show(ui, |ui| {
                            ui.strong("Bin");
                            ui.strong("Frequency");
                            ui.strong("Magnitude");
                            ui.strong("dBFS");
                            ui.end_row();
                            for (index, bin) in frame.bins.iter().enumerate() {
                                ui.monospace(index.to_string());
                                ui.monospace(format!("{:.2} Hz", bin.frequency_hz));
                                ui.monospace(format!("{:.7}", bin.magnitude));
                                ui.monospace(format!("{:.2}", bin.dbfs));
                                ui.end_row();
                            }
                        });
                });
        },
    );
}

fn diagnostics(ui: &mut egui::Ui, frame: &AnalysisFrame) {
    ui.label(format!(
        "{} Hz · {} ch · FFT {} · {:.1} ms window",
        frame.sample_rate, frame.channels, frame.fft_size, frame.latency_ms
    ));
    ui.label(format!(
        "Dominant {:.1} Hz ({}) · centroid {:.1} Hz · rolloff {:.1} Hz",
        frame.dominant_frequency_hz,
        frame.dominant_note,
        frame.spectral_centroid_hz,
        frame.spectral_rolloff_hz
    ));
    ui.label(format!(
        "Flatness {:.3} · zero crossing {:.3} · crest {:.1} dB",
        frame.spectral_flatness, frame.zero_crossing_rate, frame.crest_factor_db
    ));
    ui.label(format!(
        "Tempo {:.0} BPM · {:.0}% confidence · {} log bands",
        frame.bpm,
        frame.bpm_confidence * 100.0,
        frame.log_bands.len()
    ));
    if let Some(band) = frame.log_bands.first() {
        ui.small(format!(
            "First analysis band: {:.1} Hz · {:.1} dBFS",
            band.center_hz, band.dbfs
        ));
    }
}

fn mix(a: Color32, b: Color32, amount: f32) -> Color32 {
    let channel = |left: u8, right: u8| {
        (left as f32 + (right as f32 - left as f32) * amount.clamp(0.0, 1.0)) as u8
    };
    Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn narrow_pane_title_reserves_space_for_action_buttons() {
        for width in [120.0, 160.0, 240.0, 600.0] {
            for kind in ModuleKind::ALL {
                let context = egui::Context::default();
                let mut output = context.run_ui(egui::RawInput::default(), |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.spacing_mut().button_padding = Vec2::new(6.0, 3.0);
                    ui.horizontal(|ui| {
                        let title = pane_menu::pane_title_button(ui, kind.label());
                        assert!((title.rect.left() - ui.max_rect().left()).abs() < 0.1);
                        let pause = icons::sized_button(ui, Icon::Pause, false, 24.0, "Pause");
                        let expand =
                            icons::sized_button(ui, Icon::Fullscreen, false, 24.0, "Fullscreen");
                        assert!(title.rect.right() < pause.rect.left());
                        assert!(pause.rect.right() < expand.rect.left());
                        assert!(expand.rect.right() <= ui.max_rect().right() + 0.1);
                    });
                    assert!(ui.min_rect().width() <= width + 0.1);
                });
                output.textures_delta.clear();
            }
        }
    }

    #[test]
    fn source_picker_has_stable_width_wraps_menu_names_and_closes_on_selection() {
        let sources = vec![
            AudioSource { global_id: 1, node_name: "speakers".into(), display_name: "Speakers".into(), kind: crate::audio::SourceKind::SystemOutput },
            AudioSource { global_id: 2, node_name: "long-output".into(), display_name: "External USB Audio Interface With A Very Long Manufacturer And Device Name For Studio Speakers".into(), kind: crate::audio::SourceKind::SystemOutput },
        ];
        let context = egui::Context::default();
        let render = |selected: Option<&str>, events| {
            let mut picker_rect = Rect::NOTHING;
            let mut choice = None;
            let mut output = context.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1024.0, 700.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let mut nav = ui.new_child(egui::UiBuilder::new().max_rect(
                        Rect::from_min_max(Pos2::new(12.0, 8.0), Pos2::new(1012.0, 48.0)),
                    ));
                    nav.horizontal_centered(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().interact_size.y = 26.0;
                            ui.spacing_mut().button_padding = Vec2::new(6.0, 4.0);
                            ui.style_mut().override_font_id = Some(FontId::proportional(13.0));
                            let (response, result) =
                                audio_source_picker(ui, &sources, selected, 180.0);
                            picker_rect = response.rect;
                            choice = result;
                        });
                    });
                },
            );
            output.textures_delta.clear();
            assert!(
                (picker_rect.width() - 180.0).abs() < 0.01,
                "picker {picker_rect:?}"
            );
            assert!((picker_rect.height() - 26.0).abs() < 0.01);
            (output, picker_rect, choice)
        };
        for selected in [
            None,
            Some("speakers"),
            Some("long-output"),
            Some("unavailable"),
        ] {
            render(selected, vec![]);
        }
        let (_, rect, _) = render(Some("speakers"), vec![]);
        let click = |position, pressed| {
            vec![
                egui::Event::PointerMoved(position),
                egui::Event::PointerButton {
                    pos: position,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };
        for pressed in [true, false] {
            render(Some("speakers"), click(rect.center(), pressed));
        }
        let (menu, _, _) = render(Some("speakers"), vec![]);
        let full_label = format!("System output  {}", sources[1].display_name);
        let row = menu
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == full_label => Some(text),
                _ => None,
            })
            .expect("full device name is visible in the menu");
        assert!(row.galley.size().x <= 360.0);
        assert!(row.pos.x >= 0.0 && row.pos.x + row.galley.size().x <= 1024.0);
        assert!(
            row.galley.rows.len() > 1,
            "long names wrap instead of widening the popup"
        );
        let position = row.pos + row.galley.size() * 0.5;
        render(Some("speakers"), click(position, true));
        let (_, _, choice) = render(Some("speakers"), click(position, false));
        assert_eq!(choice.unwrap().node_name, "long-output");
        let (closed, _, _) = render(Some("long-output"), vec![]);
        assert!(!closed.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == full_label)));
    }

    #[test]
    fn sidebar_close_button_collapses_every_module() {
        for kind in ModuleKind::ALL {
            let context = egui::Context::default();
            let mut open = true;
            let mut close_rect = Rect::NOTHING;
            let mut render = |open: &mut bool, events| {
                let mut output = context.run_ui(
                    egui::RawInput {
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        if *open {
                            let close =
                                settings_header(ui, kind, kind.label(), "Panel 1 · Live · 48 kHz");
                            close_rect = close.rect;
                            if close.clicked() {
                                *open = false;
                            }
                        }
                    },
                );
                output.textures_delta.clear();
                close_rect
            };
            let close = render(&mut open, vec![]).center();
            for pressed in [true, false] {
                render(
                    &mut open,
                    vec![
                        egui::Event::PointerMoved(close),
                        egui::Event::PointerButton {
                            pos: close,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                );
            }
            assert!(!open);
        }
    }

    #[test]
    fn settings_scroll_positions_survive_closing_switching_and_resizing() {
        for kind in ModuleKind::ALL {
            let context = egui::Context::default();
            let mut pane = ModulePane::new(kind);
            let render = |pane: &ModulePane, pane_index, open, width| {
                let mut scroll = None;
                let mut output = context.run_ui(egui::RawInput::default(), |ui| {
                    if open {
                        let mut sidebar =
                            ui.new_child(egui::UiBuilder::new().id_salt("sidebar").max_rect(
                                Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 160.0)),
                            ));
                        let result =
                            settings_scroll_area(pane_index, pane).show(&mut sidebar, |ui| {
                                ui.allocate_space(Vec2::new(100.0, 1500.0));
                            });
                        scroll = Some((result.id, result.state));
                    }
                });
                output.textures_delta.clear();
                scroll
            };
            let first = pane.active_section();
            let (id, mut state) = render(&pane, 0, true, 216.0).unwrap();
            state.offset.y = 240.0;
            state.store(&context, id);
            assert!(render(&pane, 0, false, 216.0).is_none());
            pane.select_section(pane.sections()[1]);
            let (other_id, other_state) = render(&pane, 0, true, 216.0).unwrap();
            assert_ne!(id, other_id);
            assert_eq!(other_state.offset.y, 0.0);
            pane.select_section(first);
            let (restored_id, restored) = render(&pane, 0, true, 400.0).unwrap();
            assert_eq!(id, restored_id);
            assert_eq!(restored.offset.y, 240.0);
            assert_eq!(
                render(&pane, 1, true, 400.0).unwrap().1.offset.y,
                0.0,
                "another pane keeps its own scroll position"
            );
        }
    }

    #[test]
    fn inspector_resize_drag_and_double_click_reset() {
        let context = egui::Context::default();
        let content = Rect::from_min_size(Pos2::new(12.0, 56.0), Vec2::new(1400.0, 800.0));
        let mut width = DEFAULT_SETTINGS_WIDTH;
        let mut time = 0.0;
        let mut render = |width: &mut f32, events| {
            time += 0.05;
            let mut output = context.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 940.0))),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| resize_settings(ui, content, true, false, width, true),
            );
            output.textures_delta.clear();
        };
        let pointer = |pos, pressed| {
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };
        render(&mut width, vec![]);
        let start = Pos2::new(content.right() - width - 5.0, 180.0);
        render(&mut width, pointer(start, true));
        let end = Pos2::new(content.right() - 380.0 - 5.0, 180.0);
        render(&mut width, vec![egui::Event::PointerMoved(end)]);
        render(&mut width, pointer(end, false));
        assert_eq!(width, 380.0);
        for _ in 0..2 {
            render(&mut width, pointer(end, true));
            render(&mut width, pointer(end, false));
        }
        assert_eq!(width, DEFAULT_SETTINGS_WIDTH);
    }

    #[test]
    fn inspector_width_is_bounded_and_keeps_dashboard_usable() {
        for size in [Vec2::new(1000.0, 594.0), Vec2::new(1416.0, 834.0)] {
            let content = Rect::from_min_size(Pos2::new(12.0, 56.0), size);
            for requested in [100.0, DEFAULT_SETTINGS_WIDTH, 360.0, 440.0, 2000.0] {
                for help_open in [false, true] {
                    let layout = workspace_layout(content, true, help_open, requested);
                    let sidebar = layout.sidebar.unwrap();
                    assert!(sidebar.width() >= DEFAULT_SETTINGS_WIDTH);
                    assert!(sidebar.width() <= 440.0);
                    assert!(layout.dashboard.width() >= 540.0);
                    assert!(!sidebar.intersects(layout.dashboard));
                    if let Some(help) = layout.help {
                        assert_eq!(help.left(), content.left());
                        assert!(help.right() < sidebar.left());
                        assert!(!help.intersects(layout.dashboard));
                    }
                }
            }
        }
    }

    #[test]
    fn defaults_to_speakers_without_overriding_manual_choices() {
        let microphone = AudioSource {
            global_id: 1,
            node_name: "input".into(),
            display_name: "Microphone".into(),
            kind: SourceKind::Input,
        };
        let headphones = AudioSource {
            global_id: 2,
            node_name: "alsa.headphones".into(),
            display_name: "Built-in Audio Headphones".into(),
            kind: SourceKind::SystemOutput,
        };
        let speakers = AudioSource {
            global_id: 3,
            node_name: "audio_effect.j314-convolver".into(),
            display_name: "MacBook Pro J314 Speakers".into(),
            kind: SourceKind::SystemOutput,
        };
        assert!(default_output_source(&[], None, false).is_none());
        assert!(default_output_source(std::slice::from_ref(&microphone), None, false).is_none());
        let mut sources = vec![microphone, headphones];
        assert_eq!(
            default_output_source(&sources, None, false)
                .unwrap()
                .global_id,
            2
        );
        sources.push(speakers);
        assert_eq!(
            default_output_source(&sources, Some("alsa.headphones"), false)
                .unwrap()
                .global_id,
            3
        );
        assert!(
            default_output_source(&sources, Some("audio_effect.j314-convolver"), false).is_none()
        );
        for selected in ["input", "alsa.headphones", "disconnected-manual-source"] {
            assert!(default_output_source(&sources, Some(selected), true).is_none());
        }
        sources.reverse();
        assert_eq!(
            default_output_source(&sources, None, false)
                .unwrap()
                .global_id,
            3
        );
    }

    #[test]
    fn dock_resize_guides_are_centered_in_the_visible_gap_at_each_display_scale() {
        for scale in [1.0, 1.5, 2.0] {
            for kind in [DockKind::Signals, DockKind::Macros] {
                let ctx = egui::Context::default();
                ctx.set_pixels_per_point(scale);
                let theme = AppTheme::default();
                let mut requested = workspace::default_macros_height();
                let mut gap = Rect::NOTHING;
                for _ in 0..2 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(
                                Pos2::ZERO,
                                Vec2::new(1200.0, 800.0),
                            )),
                            events: vec![egui::Event::PointerMoved(Pos2::new(
                                500.0,
                                730.0 - requested + 1.0,
                            ))],
                            ..Default::default()
                        },
                        |ui| {
                            let mut layout = WorkspaceLayout {
                                dashboard: Rect::from_min_max(
                                    Pos2::new(12.0, 60.0),
                                    Pos2::new(1100.0, 730.0),
                                ),
                                sidebar: None,
                                help: None,
                            };
                            let dock = resize_performance_dock(
                                ui,
                                &mut layout,
                                &mut requested,
                                kind,
                                &theme,
                                true,
                            );
                            gap = Rect::from_min_max(
                                layout.dashboard.left_bottom(),
                                Pos2::new(layout.dashboard.right(), dock.top() + 8.0),
                            );
                        },
                    );
                    output.textures_delta.clear();
                    if !ctx
                        .read_response(egui::Id::new(kind.id()))
                        .is_some_and(|r| r.hovered())
                    {
                        continue;
                    }
                    let line = output
                        .shapes
                        .iter()
                        .find_map(|s| match &s.shape {
                            egui::Shape::LineSegment { points, stroke }
                                if stroke.color == theme.muted.gamma_multiply(0.8) =>
                            {
                                Some((points, stroke))
                            }
                            _ => None,
                        })
                        .expect("hovered resize guide");
                    assert!((line.0[0].y - gap.center().y).abs() <= 0.51 / scale);
                    assert!((line.1.width * scale - 1.0).abs() < 0.001);
                    let grip = ctx.read_response(egui::Id::new(kind.id())).unwrap().rect;
                    assert!((grip.center().y - gap.center().y).abs() < 0.001);
                }
                assert!(
                    ctx.read_response(egui::Id::new(kind.id()))
                        .unwrap()
                        .hovered()
                );
            }
        }
    }

    #[test]
    fn performance_dock_reserves_plot_space_and_keeps_help_and_inspector_separate() {
        for width in [crate::workspace::MIN_WINDOW_SIZE[0], 1024.0, 1440.0, 1800.0] {
            for help in [false, true] {
                for height in [236.0, 320.0, 390.0, 600.0] {
                    let content = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 658.0));
                    let mut layout = workspace_layout(content, true, help, 236.0);
                    if let Some(help) = layout.help {
                        assert_eq!(help.x_range(), layout.dashboard.x_range());
                    }
                    let bar = dock_performance(&mut layout, height, true);
                    assert!(layout.dashboard.height() >= 90.0);
                    assert!(!bar.intersects(layout.dashboard));
                    assert!(!bar.intersects(layout.sidebar.unwrap()));
                    if let Some(help) = layout.help {
                        assert!(!help.intersects(bar));
                        assert!(!help.intersects(layout.dashboard));
                        assert_eq!(help.top(), bar.top() + 8.0);
                        assert_eq!(help.bottom(), bar.bottom() - 8.0);
                        assert_eq!(help.left(), content.left());
                        assert_eq!(help.width(), DEFAULT_SETTINGS_WIDTH);
                        assert_eq!(bar.left(), help.right() + 10.0);
                    }
                    assert!(content.contains_rect(bar));
                }
            }
        }
    }

    #[test]
    fn drawer_motion_is_time_based_reversible_and_keeps_inspector_controls_full_width() {
        for fps in [30, 60, 120] {
            let ctx = egui::Context::default();
            let content = Rect::from_min_max(Pos2::new(12.0, 40.0), Pos2::new(1200.0, 800.0));
            let width = 320.0;
            let mut time = 0.0;
            let mut step = |open| {
                time += 1.0 / f64::from(fps);
                let mut openness = 0.0;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        time: Some(time),
                        predicted_dt: 1.0 / fps as f32,
                        ..Default::default()
                    },
                    |ui| openness = drawer_openness(ui.ctx(), "inspector", open),
                );
                output.textures_delta.clear();
                openness
            };
            assert_eq!(step(false), 0.0, "restored closed drawer stays closed");
            let mut previous = 0.0;
            for _ in 0..fps / 10 {
                let p = step(true);
                assert!(
                    p > previous && p < 1.0,
                    "opening must slide over several frames"
                );
                let layout = workspace_layout_animated(content, p, true, width, true);
                let drawer = layout.sidebar.unwrap();
                assert!(
                    (drawer.width() - width).abs() < 0.001,
                    "controls must not squeeze while sliding"
                );
                assert!(drawer.right() > content.right());
                assert!(layout.dashboard.right() < drawer.left());
                assert!(!layout.help.unwrap().intersects(drawer));
                previous = p;
            }
            assert!(
                (previous - 0.43).abs() < 0.07,
                "same motion at every frame rate"
            );
            let reversed = step(false);
            assert!(
                reversed > 0.0 && reversed < previous,
                "mid-slide close must reverse in place"
            );
            for _ in 0..fps {
                step(false);
            }
            assert_eq!(step(false), 0.0);
            assert!(
                workspace_layout_animated(content, 0.0, false, width, true)
                    .sidebar
                    .is_none()
            );
            for _ in 0..fps {
                step(true);
            }
            assert_eq!(step(true), 1.0);
            assert_eq!(
                workspace_layout_animated(content, 1.0, false, width, true)
                    .sidebar
                    .unwrap()
                    .right(),
                content.right()
            );
        }
    }

    #[test]
    fn info_view_never_overlaps_dashboard_or_settings() {
        for size in [
            Vec2::from(crate::workspace::MIN_WINDOW_SIZE),
            Vec2::new(1024.0, 700.0),
            Vec2::new(1440.0, 940.0),
        ] {
            let content = Rect::from_min_max(
                Pos2::new(12.0, 56.0),
                (size - Vec2::new(12.0, 40.0)).to_pos2(),
            );
            for sidebar_open in [false, true] {
                for help_open in [false, true] {
                    let layout =
                        workspace_layout(content, sidebar_open, help_open, DEFAULT_SETTINGS_WIDTH);
                    assert!(content.contains_rect(layout.dashboard));
                    assert!(layout.dashboard.is_positive());
                    if let Some(help) = layout.help {
                        assert_eq!(help.x_range(), layout.dashboard.x_range());
                        assert_eq!(
                            help.left_bottom(),
                            content.left_bottom() - Vec2::new(0.0, crate::global_bar::HEIGHT)
                        );
                        assert!(!help.intersects(layout.dashboard));
                        if let Some(sidebar) = layout.sidebar {
                            assert!(!help.intersects(sidebar));
                            assert!(sidebar.height() >= 400.0);
                        }
                    }
                    if let Some(sidebar) = layout.sidebar {
                        assert_eq!(sidebar.right(), content.right());
                        assert_eq!(sidebar.top(), content.top());
                        assert_eq!(
                            sidebar.bottom(),
                            content.bottom() - crate::global_bar::HEIGHT
                        );
                        assert_eq!(layout.dashboard.right(), sidebar.left() - 10.0);
                    }
                    if !sidebar_open && !help_open {
                        assert_eq!(layout.dashboard.right(), content.right() - 12.0);
                        assert_eq!(
                            layout.dashboard.bottom(),
                            content.bottom() - crate::global_bar::HEIGHT
                        );
                    }
                }
            }
        }
    }
}
