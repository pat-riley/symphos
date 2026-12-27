use super::*;
use egui::{Event, Key, Modifiers};
use workspace_ui::BrowserTab;

fn key(key: Key) -> Vec<Event> {
    [true, false]
        .map(|pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        })
        .to_vec()
}

fn click(app: &mut SymphosApp, ctx: &egui::Context, now: Instant, pos: Pos2) {
    workspace_frame(
        app,
        ctx,
        now,
        vec![Event::PointerMoved(pos), button(pos, true)],
    );
    workspace_frame(app, ctx, now, vec![button(pos, false)]);
}

#[test]
fn browser_arrows_follow_sections_and_nested_presets_without_changing_the_mix() {
    let mut app = app();
    let ctx = egui::Context::default();
    let now = Instant::now();
    app.manager.library_open = false;
    app.inspecting_macro = Some(3);
    settle_drawers(&mut app, &ctx, now);
    click(&mut app, &ctx, now, component_browser_toggle(&ctx));
    settle_drawers(&mut app, &ctx, now);
    let press = |app: &mut SymphosApp, k| workspace_frame(app, &ctx, now, key(k));
    press(&mut app, Key::ArrowDown);
    assert_eq!(app.manager.browser_tab, BrowserTab::Presets);
    assert_eq!(app.inspecting_macro, Some(3));
    press(&mut app, Key::ArrowUp);
    assert_eq!(app.manager.browser_tab, BrowserTab::Visualizers);
    let count = app.open_panes().len();
    for k in [
        Key::ArrowRight,
        Key::ArrowDown,
        Key::ArrowRight,
        Key::ArrowDown,
        Key::ArrowLeft,
        Key::ArrowDown,
    ] {
        press(&mut app, k);
    }
    assert_eq!(app.open_panes().len(), count);
    press(&mut app, Key::Enter);
    assert_eq!(app.open_panes().len(), count + 1);
    assert_eq!(app.panes[app.selected_pane].kind, ModuleKind::Spectrum);
    assert!(app.panes[app.selected_pane].instrument_preset.is_some());
    press(&mut app, Key::Escape);
    press(&mut app, Key::End);
    assert_eq!(app.manager.browser_tab, BrowserTab::Project);
    press(&mut app, Key::Home);
    assert_eq!(app.manager.browser_tab, BrowserTab::Collection(0));
}

#[test]
fn browser_search_and_collection_shortcuts_preserve_the_original() {
    let mut app = app();
    let dir = std::env::temp_dir().join(format!("symphos-browser-keys-{}", std::process::id()));
    app.storage = Storage::new(dir.clone());
    let ctx = egui::Context::default();
    let now = Instant::now();
    app.manager.library_open = true;
    app.manager.browser_tab = BrowserTab::Presets;
    app.manager.search_library();
    settle_drawers(&mut app, &ctx, now);
    let count = app.open_panes().len();
    let n = app.storage.presets.len();
    workspace_frame(
        &mut app,
        &ctx,
        now,
        vec![Event::Text("frequency spectrum".into())],
    );
    let press = |app: &mut SymphosApp, k| workspace_frame(app, &ctx, now, key(k));
    press(&mut app, Key::ArrowDown);
    press(&mut app, Key::Num1);
    assert_eq!(app.storage.favorites.len(), 1);
    let id = app.storage.favorites.first().unwrap().clone();
    assert!(
        app.storage
            .instrument_presets(ModuleKind::Spectrum, None)
            .iter()
            .any(|p| p.id == id)
    );
    press(&mut app, Key::Escape);
    press(&mut app, Key::Home);
    press(&mut app, Key::F2);
    workspace_frame(&mut app, &ctx, now, vec![Event::Text("Live set".into())]);
    press(&mut app, Key::Enter);
    assert_eq!(app.storage.browser.names[0], "Live set");
    press(&mut app, Key::ArrowRight);
    press(&mut app, Key::Backspace);
    assert!(app.storage.favorites.is_empty());
    assert_eq!(app.storage.presets.len(), n);
    assert_eq!(app.open_panes().len(), count);
    app.storage.tag(&id, 0);
    app.storage.tag(&id, 2);
    app.storage.tag("instrument:abc", 0);
    app.storage.edit_collection(0, None);
    let mut reload = Storage::new(dir.clone());
    assert!(reload.favorites.is_empty());
    assert_eq!(reload.browser.removed, 1);
    assert_eq!(reload.browser.colors[&id], 4);
    assert!(!reload.browser.colors.contains_key("instrument:abc"));
    reload.edit_collection(0, Some("Rehearsal".into()));
    assert_eq!(reload.browser.removed, 0);
    assert_eq!(reload.browser.names[0], "Rehearsal");
    assert_eq!(reload.presets.len(), n);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn pane_delete_uses_clicked_slot_and_respects_search_preview_and_undo() {
    for code in [Key::Delete, Key::Backspace] {
        let mut app = app();
        let ctx = egui::Context::default();
        let now = Instant::now();
        app.manager.library_open = true;
        settle_drawers(&mut app, &ctx, now);
        let first = app
            .tiles
            .as_ref()
            .unwrap()
            .geometry(app.scene_library.canvas.unwrap())
            .0[0]
            .1;
        let count = app.open_panes().len();
        let press = |app: &mut SymphosApp| workspace_frame(app, &ctx, now, key(code));
        press(&mut app);
        assert_eq!(app.open_panes().len(), count);
        click(&mut app, &ctx, now, first.center());
        let id = app.selected_pane;
        app.manager.search_library();
        workspace_frame(&mut app, &ctx, now, vec![]);
        press(&mut app);
        assert_eq!(app.open_panes().len(), count);
        app.apply_pane_content(id, pane_menu::PaneContent::Visualizer(1));
        click(&mut app, &ctx, now, first.center());
        press(&mut app);
        assert_eq!(app.open_panes().len(), count);
        assert!(!app.studio.pane_views.contains_key(&id));
        click(&mut app, &ctx, now, first.center());
        press(&mut app);
        assert!(!app.canvas_layout().unwrap().ids().contains(&id));
        assert_eq!(app.open_panes().len(), count);
        press(&mut app);
        assert_eq!(app.canvas_layout().unwrap().ids().len(), count - 1);
        app.undo_edit(false);
        assert_eq!(app.canvas_layout().unwrap().ids().len(), count);
        assert_eq!(app.open_panes().len(), count);
    }
}

#[test]
fn browser_gradient_search_only_applies_on_enter() {
    use crate::colors::Palette;
    let mut app = app();
    let ctx = egui::Context::default();
    let now = Instant::now();
    app.manager.browser_tab = BrowserTab::Colors;
    app.manager.search_library();
    let target = app.selected_pane;
    app.panes[target].apply_palette(Palette::Aurora);
    settle_drawers(&mut app, &ctx, now);
    workspace_frame(&mut app, &ctx, now, vec![Event::Text("sunset".into())]);
    workspace_frame(&mut app, &ctx, now, key(Key::ArrowDown));
    assert_eq!(app.panes[target].current_palette(), Some(Palette::Aurora));
    workspace_frame(&mut app, &ctx, now, key(Key::Enter));
    let palette = app.panes[target].current_palette().unwrap();
    assert!(palette.label().to_lowercase().contains("sunset"));
}

#[test]
fn dragging_project_video_to_a_collection_twice_keeps_one_membership() {
    use crate::media::files::{AssetRef, Kind};
    let mut app = app();
    let dir = std::env::temp_dir().join(format!("symphos-browser-drop-{}", std::process::id()));
    app.storage = Storage::new(dir.clone());
    let video = AssetRef {
        id: "d".repeat(32),
        name: "Live.mov".into(),
        kind: Kind::Video,
        bytes: 42000,
    };
    crate::media::remember_asset(&mut app.scenes.media, video.clone());
    let ctx = egui::Context::default();
    let now = Instant::now();
    app.manager.library_open = true;
    app.manager.browser_tab = BrowserTab::Project;
    settle_drawers(&mut app, &ctx, now);
    let start = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("test-media-disk", &video.id))))
        .unwrap()
        .center();
    let end = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("test-collection", 2u8))))
        .unwrap()
        .center();
    let count = app.open_panes().len();
    for _ in 0..2 {
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![Event::PointerMoved(start), button(start, true)],
        );
        workspace_frame(
            &mut app,
            &ctx,
            now,
            vec![Event::PointerMoved(start.lerp(end, 0.5))],
        );
        workspace_frame(&mut app, &ctx, now, vec![Event::PointerMoved(end)]);
        workspace_frame(&mut app, &ctx, now, vec![button(end, false)]);
        assert_eq!(
            app.storage
                .browser
                .colors
                .get(&format!("media:{}", video.id)),
            Some(&4)
        );
    }
    click(&mut app, &ctx, now, end);
    let output = workspace_frame(&mut app, &ctx, now, vec![]);
    assert_eq!(app.manager.browser_tab, BrowserTab::Collection(2));
    assert!(
        output
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == video.name))
    );
    assert_eq!(app.open_panes().len(), count);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn browser_categories_keep_full_contrast_when_collapsed() {
    let mut app = app();
    app.theme = crate::theme::ThemeChoice::Live.resolve(&app.theme);
    app.manager.library_open = true;
    let ctx = egui::Context::default();
    let now = Instant::now();
    settle_drawers(&mut app, &ctx, now);
    for expanded in [true, false] {
        let output = workspace_frame(&mut app, &ctx, now, vec![]);
        let header = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text == "Primitives" => Some(t),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            header.galley.job.sections[0].format.color,
            app.theme.foreground
        );
        assert_eq!(
            output.shapes.iter().any(|s| matches!(&s.shape,
                egui::Shape::Text(t) if t.galley.job.text == "Frequency spectrum" && t.pos.x < app.scene_library.canvas.unwrap().left()
            )),
            expanded
        );
        if expanded {
            click(&mut app, &ctx, now, header.pos + header.galley.size() * 0.5);
        }
    }
}

#[test]
fn scene_clip_browser_drag_instrument_and_preset_to_exact_slot() {
    use crate::scenes::Action;
    let mut app = app();
    let ctx = egui::Context::default();
    let now = Instant::now();
    app.sidebar_open = false;
    app.tiles = None;
    app.panes.truncate(1);
    app.manager.reveal_instrument(ModuleKind::Spectrum);
    app.scenes = crate::scenes::Book::new(app.capture_scene());
    app.toggle_session();
    settle_drawers(&mut app, &ctx, now);

    let drag = |app: &mut SymphosApp, label: &str, dest: egui::Id| {
        let out = workspace_frame(app, &ctx, now, vec![]);
        // The space after the actual tracks is one drop target per row.
        let drop_area = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("add-track", 0usize))))
            .unwrap();
        assert!(!out.shapes.iter().any(|shape| match &shape.shape {
            egui::Shape::Text(t) => t.galley.job.text.ends_with("+  Instrument"),
            egui::Shape::Rect(r) =>
                drop_area.contains(r.rect.center()) && r.rect.size() == Vec2::splat(8.),
            _ => false,
        }));
        let from = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text == label && t.pos.x < 450. => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .expect("browser row");

        workspace_frame(
            app,
            &ctx,
            now,
            vec![Event::PointerMoved(from), button(from, true)],
        );
        workspace_frame(
            app,
            &ctx,
            now,
            vec![Event::PointerMoved(from + Vec2::X * 14.)],
        );
        assert!(egui::DragAndDrop::has_payload_of_type::<DragPayload>(&ctx));
        workspace_frame(app, &ctx, now, vec![]);
        let to = ctx.data(|d| d.get_temp::<Rect>(dest)).unwrap().center();
        workspace_frame(app, &ctx, now, vec![Event::PointerMoved(to)]);
        workspace_frame(app, &ctx, now, vec![button(to, false)]);
        let action = app.pending_scene.take().expect("browser drop handled");
        app.begin_edit(true);
        app.scene_action(action);
        app.finish_edit();
        workspace_frame(app, &ctx, now, vec![]);
    };
    drag(
        &mut app,
        ModuleKind::Spectrum.label(),
        egui::Id::new(("add-track", 0usize)),
    );
    assert_eq!(app.open_panes(), vec![0]);
    let scene = app.scenes.launcher.as_ref().unwrap().at_slot(0).unwrap();
    assert_eq!(scene.name, "Scene 1");
    assert_eq!(scene.state.panes.len(), 1);
    assert_eq!(scene.state.panes[0].kind, ModuleKind::Spectrum);
    assert!(
        scene
            .state
            .macros
            .as_ref()
            .unwrap()
            .all_slots()
            .any(|s| s.parameter.is_some())
    );
    let p = app.storage.instrument_presets(ModuleKind::Spectrum, None)[1].clone();
    let slot = crate::scenes::launcher::cell(0, 1);
    drag(&mut app, &p.name, egui::Id::new(("scene-slot", slot)));
    let grid = app.scenes.launcher.as_ref().unwrap();
    assert_eq!(grid.clips.len(), 2);
    assert_eq!(grid.at_slot(slot).unwrap().name, p.name);
    let id = grid.at_slot(slot).unwrap().id;
    app.undo_edit(false);
    assert!(
        app.scenes
            .launcher
            .as_ref()
            .unwrap()
            .at_slot(slot)
            .is_none()
    );
    app.undo_edit(true);
    app.studio.master_pane = Some(Edge::Right);
    app.scene_action(Action::Launch(id));
    assert_eq!(app.studio.master_pane, Some(Edge::Right));
    let PresetContent::Component(settings) = p.content else {
        unreachable!()
    };
    assert!(app.panes[0].copy_settings() == *settings);
    drag(
        &mut app,
        ModuleKind::Spectrum.label(),
        egui::Id::new("append-track"),
    );
    assert_eq!(app.open_panes().len(), 2);
    assert_eq!(app.track_pane(1), Some(1));
    assert!(app.panes[0].copy_settings() == *settings);
    assert!(app.scenes.valid());
}

#[test]
fn projects_sidebar_opens_saved_cross_track_mappings_and_protects_unsaved_changes() {
    let mut app = app();
    let dir = std::env::temp_dir().join(format!("symphos-projects-sidebar-{}", std::process::id()));
    app.storage = Storage::new(dir.clone());
    let ctx = egui::Context::default();
    let now = Instant::now();
    app.new_project_from(&ctx, crate::project::Template::Analyzer);
    for i in 0..2 {
        app.scene_macros.add_starters(&app.panes, i);
        let target = app.panes[i].target_context();
        let spec = app.scene_macros.slots_for(&target)[0]
            .parameter
            .clone()
            .unwrap();
        app.scene_macros.project[0].add_destination(
            &crate::macros::ParameterDrag {
                context: target,
                spec,
            },
            Default::default(),
        );
    }
    app.ensure_launcher();
    app.scene_action(crate::scenes::Action::Row(0));
    assert_eq!(app.scene_macros.project[0].routes().count(), 2);
    let path = dir.join("Projects/Set/Set.symphos.json");
    app.save_project(&ctx, &path);
    app.finish_save(&ctx);
    app.new_project(&ctx);
    app.manager.library_open = false;
    app.manager.toggle_library(&ctx);
    settle_drawers(&mut app, &ctx, now);
    for k in [Key::End, Key::ArrowUp, Key::ArrowRight] {
        workspace_frame(&mut app, &ctx, now, key(k));
    }
    assert_eq!(app.manager.browser_tab, BrowserTab::Projects);
    app.scenes.current_mut().unwrap().name = "Work in progress".into();
    workspace_frame(&mut app, &ctx, now, key(Key::Enter));
    assert!(
        matches!(&app.project_dialog.pending,Some(crate::project::Replacement::Open(p)) if p==&path.canonicalize().unwrap())
    );
    assert_eq!(app.scenes.current().unwrap().name, "Work in progress");
    app.finish_project_replacement(&ctx);
    assert_eq!(app.scene_macros.project[0].routes().count(), 2);
    assert!(!app.project_changed(&ctx));
    let _ = std::fs::remove_dir_all(dir);
}
