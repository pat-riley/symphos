//! The browser owns browsing state only. Opening a folder, selecting a row or
//! changing a collection must never modify the playing scene.
use super::*;
use crate::media::{Catalog, files::Kind};
use BrowserTab::*;
use egui::{Align2, Key, Pos2};
mod keyboard;
pub(crate) use keyboard::Cursor;

const SECTIONS: [(BrowserTab, &str); 7] = [
    (Visualizers, "Visualizers"),
    (Presets, "All Presets"),
    (Media, "Media"),
    (Colors, "Gradients"),
    (User, "User Library"),
    (Projects, "Projects"),
    (Project, "Current Project"),
];

const COLLECTIONS: [(&str, [u8; 3]); 7] = [
    ("Favorites", [255, 81, 92]),
    ("Orange", [255, 147, 57]),
    ("Yellow", [251, 211, 66]),
    ("Green", [86, 207, 124]),
    ("Blue", [73, 173, 248]),
    ("Purple", [168, 127, 244]),
    ("Pink", [245, 110, 190]),
];

#[derive(Default)]
pub(super) struct Browser {
    query: String,
    expanded: std::collections::BTreeSet<String>,
    cursor: Cursor,
    scroll_location: bool,
    editing: bool,
    focus_search: bool,
    focus_locations: bool,
    reveal: Option<ModuleKind>,
    rename: Option<(u8, String, bool)>,
}

fn color(i: u8) -> Color32 {
    let [r, g, b] = COLLECTIONS[i as usize].1;
    Color32::from_rgb(r, g, b)
}
pub(super) fn name(storage: &Storage, i: u8) -> &str {
    let label = &storage.browser.names[i as usize];
    if label.is_empty() {
        COLLECTIONS[i as usize].0
    } else {
        label
    }
}
fn instrument_key(kind: ModuleKind) -> String {
    format!(
        "instrument:{}",
        crate::visualizer_catalog::builtin()
            .descriptor(kind)
            .id
            .as_str()
    )
}

fn tags(storage: &Storage, id: &str) -> u8 {
    storage.browser.colors.get(id).copied().unwrap_or_default()
        | u8::from(storage.favorites.contains(id))
}
fn text(ui: &egui::Ui, rect: Rect, s: &str, tint: Color32) {
    let mut job = egui::text::LayoutJob::simple(
        s.into(),
        FontId::proportional(12.),
        tint,
        rect.width().max(1.),
    );
    job.wrap.max_rows = 1;
    let label = ui.painter().layout_job(job);
    ui.painter_at(rect).galley(
        rect.left_center() - Vec2::new(0., label.size().y * 0.5),
        label,
        tint,
    );
}
fn heading(ui: &mut egui::Ui, label: &str, theme: &AppTheme) -> Rect {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.), Sense::hover());
    ui.painter().text(
        r.left_center() + Vec2::new(9., 3.),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.),
        theme.muted,
    );
    r
}

fn highlight(ui: &egui::Ui, rect: Rect, theme: &AppTheme, focused: bool) {
    ui.painter()
        .rect_filled(rect, 0., if focused { theme.selection } else { theme.card });
    ui.painter().rect_filled(
        Rect::from_min_size(rect.min, Vec2::new(2., rect.height())),
        0.,
        if focused { theme.accent } else { theme.muted },
    );
}

impl Manager {
    pub fn show_media(&mut self) {
        self.change_location(Media);
    }
    pub fn search_library(&mut self) {
        self.library_open = true;
        self.browser.focus_search = true;
    }
    pub fn reveal_instrument(&mut self, kind: ModuleKind) {
        self.library_open = true;
        self.change_location(Visualizers);
        self.browser.reveal = Some(kind);
    }
    pub fn browser_frame(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        theme: &AppTheme,
        storage: &Storage,
    ) -> (Rect, Vec<Action>) {
        let mut actions = Vec::new();
        browser_style(ui, theme);
        ui.interact(
            rect,
            keyboard::locations(),
            Sense::focusable_noninteractive(),
        );
        ui.interact(rect, keyboard::results(), Sense::focusable_noninteractive());
        if std::mem::take(&mut self.browser.focus_locations) && self.library_open {
            ui.memory_mut(|m| m.request_focus(keyboard::locations()));
        }
        let line = ui.visuals().widgets.noninteractive.bg_stroke;
        ui.painter().rect_filled(rect, 0., ui.visuals().panel_fill);
        let mut top = rect;
        top.max.y = top.top() + 38.;
        let mut search =
            ui.new_child(egui::UiBuilder::new().max_rect(top.shrink2(Vec2::new(8., 7.))));
        search.horizontal_centered(|ui| {
            let clear = !self.browser.query.is_empty();
            let field = ui.add_sized(
                [ui.available_width() - if clear { 29. } else { 0. }, 23.],
                egui::TextEdit::singleline(&mut self.browser.query)
                    .id(keyboard::search())
                    .vertical_align(Align::Center)
                    .margin(egui::Margin::symmetric(6, 0))
                    .hint_text(
                        crate::shortcuts::platform_label(if self.browser_tab == Colors {
                            "Search gradients (Ctrl+F)"
                        } else {
                            "Search library (Ctrl+F)"
                        })
                        .into_owned(),
                    )
                    .char_limit(96),
            );
            if std::mem::take(&mut self.browser.focus_search) {
                field.request_focus();
            }
            if field.changed() {
                self.browser.cursor = Cursor::default();
            }
            if clear && icons::sized_button(ui, Icon::Close, false, 20., "Clear search").clicked() {
                self.browser.query.clear();
                self.browser.cursor = Cursor::default();
                field.request_focus();
            }
        });
        let mut nav = rect;
        nav.min.y = top.bottom();
        let split = ui.id().with("library-divider");
        let default = if rect.width() < 355. { 110. } else { 134. };
        let limit = (rect.width() - 154.).clamp(100., 230.);
        let preferred = ui
            .data_mut(|d| d.get_persisted::<f32>(split))
            .unwrap_or(default);
        nav.max.x = nav.min.x + preferred.clamp(100., limit);
        let mut left = ui.new_child(egui::UiBuilder::new().max_rect(nav).id_salt("locations"));
        left.set_clip_rect(nav.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut left, |ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                self.collections(ui, theme, storage, &mut actions);
                for (tab, label) in SECTIONS {
                    match tab {
                        Visualizers => {
                            heading(ui, "Library", theme);
                        }
                        User => {
                            heading(ui, "Places", theme);
                        }
                        _ => {}
                    }
                    let label = if nav.width() < 120. && tab == Project {
                        "Current"
                    } else {
                        label
                    };
                    self.location(ui, tab, label, theme);
                }
            });
        ui.painter().hline(rect.x_range(), top.bottom(), line);
        let handle = ui
            .interact(
                Rect::from_center_size(nav.right_center(), Vec2::new(7., nav.height())),
                split,
                Sense::click_and_drag(),
            )
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
            .on_hover_text("Drag to resize · Double-click to reset");
        if handle.double_clicked() {
            ui.data_mut(|d| d.remove::<f32>(split));
        } else if handle.dragged() {
            let width = (nav.width() + handle.drag_delta().x).clamp(100., limit);
            ui.data_mut(|d| d.insert_persisted(split, width));
        }
        ui.painter().vline(
            nav.right(),
            nav.y_range(),
            if handle.hovered() || handle.dragged() {
                Stroke::new(1., theme.accent)
            } else {
                line
            },
        );
        (
            Rect::from_min_max(nav.right_top() + Vec2::X, rect.max - Vec2::X * 3.),
            actions,
        )
    }
    pub(crate) fn projects(
        &mut self,
        ui: &mut egui::Ui,
        theme: &AppTheme,
        files: &[(String, std::path::PathBuf)],
    ) -> Option<std::path::PathBuf> {
        let mut open = None;
        let query = self.browser.query.trim().to_lowercase();
        let cursor = &mut self.browser.cursor;
        cursor.begin();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                let mut any = false;
                for (name, path) in files
                    .iter()
                    .filter(|(name, _)| name.to_lowercase().contains(&query))
                {
                    any = true;
                    let (row, _) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 26.), Sense::hover());
                    let response = ui.interact(row, ui.id().with(path), Sense::click());
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name)
                    });
                    if cursor.register(&response, None, None) {
                        highlight(
                            ui,
                            row,
                            theme,
                            ui.memory(|m| m.has_focus(keyboard::results())),
                        );
                    } else if response.hovered() {
                        ui.painter()
                            .rect_filled(row, 0., theme.foreground.gamma_multiply(0.07));
                    }
                    icons::browser_icon(
                        ui,
                        Rect::from_center_size(row.left_center() + Vec2::X * 14., Vec2::splat(16.)),
                        Icon::Save,
                        theme.muted,
                    );
                    text(
                        ui,
                        Rect::from_min_max(row.min + Vec2::X * 28., row.max),
                        name,
                        theme.foreground,
                    );
                    if response.double_clicked() || cursor.enter(&response) {
                        open = Some(path.clone());
                    }
                    response.on_hover_text(format!("Double-click to open\n{}", path.display()));
                }
                if !any {
                    ui.add_space(8.);
                    ui.weak(if query.is_empty() {
                        "Saved projects appear here."
                    } else {
                        "No matching projects"
                    });
                }
            });
        cursor.finish(ui.ctx());
        open
    }
    fn collections(
        &mut self,
        ui: &mut egui::Ui,
        theme: &AppTheme,
        storage: &Storage,
        actions: &mut Vec<Action>,
    ) {
        let header = heading(ui, "Collections", theme);
        let edit = Rect::from_min_max(header.right_top() - Vec2::X * 36., header.max);
        let button = ui.interact(edit, ui.id().with("edit-collections"), Sense::click());
        ui.painter().text(
            edit.center() + Vec2::Y * 3.,
            Align2::CENTER_CENTER,
            if self.browser.editing { "Done" } else { "Edit" },
            FontId::proportional(11.),
            if button.hovered() || self.browser.editing {
                theme.accent
            } else {
                theme.foreground
            },
        );
        if button
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Rename, delete or restore collections")
            .clicked()
        {
            self.browser.editing = !self.browser.editing;
        }
        for i in 0..7 {
            let label = name(storage, i);
            if let Some((index, edit, focus)) = &mut self.browser.rename
                && *index == i
            {
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 25.), Sense::hover());
                let keyboard = ui
                    .input(|input| input.key_pressed(Key::Enter) || input.key_pressed(Key::Escape));
                if let Some(save) = inline_strip_name(ui, rect, edit, focus, theme.selection) {
                    if save {
                        actions.push(Action::EditCollection(i, Some(edit.trim().into())));
                    }
                    self.browser.rename = None;
                    if keyboard {
                        ui.memory_mut(|m| m.request_focus(keyboard::locations()));
                    }
                }
                continue;
            }
            let removed = storage.browser.removed & (1 << i) != 0;
            if removed && !self.browser.editing {
                continue;
            }
            if self.browser.editing {
                let (mut row, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.), Sense::hover());
                let end = row.right();
                row.max.x -= 22.;
                let edit = ui.interact(row, ui.id().with(("rename-collection", i)), Sense::click());
                if edit.hovered() {
                    ui.painter().rect_filled(row, 0., theme.card);
                }
                ui.painter().rect_filled(
                    Rect::from_center_size(row.left_center() + Vec2::X * 15., Vec2::splat(8.)),
                    2.,
                    color(i),
                );
                row.min.x += 27.;
                text(
                    ui,
                    row,
                    if removed { "New…" } else { label },
                    if removed {
                        theme.muted
                    } else {
                        theme.foreground
                    },
                );
                if edit
                    .on_hover_text(if removed {
                        "Create a collection"
                    } else {
                        "Rename collection"
                    })
                    .clicked()
                {
                    self.browser.rename = Some((i, label.into(), true));
                }
                let icon_rect = Rect::from_min_max(row.right_top(), Pos2::new(end, row.bottom()));
                let action = ui.interact(
                    icon_rect,
                    ui.id().with(("remove-collection", i)),
                    Sense::click(),
                );
                icons::paint(
                    ui,
                    icon_rect,
                    if removed { Icon::Plus } else { Icon::Close },
                    if action.hovered() {
                        theme.accent
                    } else {
                        theme.muted
                    },
                );
                if action
                    .on_hover_text(if removed {
                        "Create a collection"
                    } else {
                        "Delete collection…"
                    })
                    .clicked()
                {
                    if removed {
                        self.browser.rename = Some((i, label.into(), true));
                    } else {
                        self.delete_collection = Some(i);
                    }
                }
                continue;
            }
            let resp = self.location(ui, Collection(i), label, theme);
            if let Some(payload) = resp.dnd_hover_payload::<DragPayload>() {
                let key = match payload.as_ref() {
                    DragPayload::Component(kind) => Some(instrument_key(*kind)),
                    DragPayload::Preset(id) => Some(id.clone()),
                    DragPayload::Media(MediaPayload::Disk(asset)) => {
                        Some(format!("media:{}", asset.id))
                    }
                    _ => None,
                };
                if let Some(id) = key {
                    ui.painter().rect_stroke(
                        resp.rect,
                        2.,
                        Stroke::new(1., color(i)),
                        egui::StrokeKind::Inside,
                    );
                    if resp.dnd_release_payload::<DragPayload>().is_some()
                        && tags(storage, &id) & (1 << i) == 0
                    {
                        actions.push(Action::Tag(id, i));
                    }
                }
            }
            if resp.double_clicked() {
                self.browser.rename = Some((i, label.into(), true));
            }
            crate::dropdown::context_popup(ui, egui::Popup::context_menu(&resp)).show(|ui| {
                if ui.button("Rename collection…").clicked() {
                    self.browser.rename = Some((i, label.into(), true));
                    ui.close();
                }
                if ui.button("Delete collection…").clicked() {
                    self.delete_collection = Some(i);
                    ui.close();
                }
            });
        }
    }

    fn location(
        &mut self,
        ui: &mut egui::Ui,
        tab: BrowserTab,
        label: &str,
        theme: &AppTheme,
    ) -> egui::Response {
        let (rect, resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 23.), Sense::click());
        #[cfg(test)]
        ui.data_mut(|d| match tab {
            Collection(i) => {
                d.insert_temp(egui::Id::new(("test-collection", i)), rect);
            }
            Visualizers => {
                d.insert_temp(egui::Id::new("test-visualizer-tool"), rect);
            }
            Media => {
                d.insert_temp(egui::Id::new("test-media-tool"), rect);
            }
            Colors => {
                d.insert_temp(egui::Id::new("test-colors-tool"), rect);
            }
            _ => {}
        });
        if resp.clicked() {
            self.change_location(tab);
            ui.memory_mut(|m| m.request_focus(keyboard::locations()));
        }
        let on = self.browser_tab == tab;
        if on {
            highlight(
                ui,
                rect,
                theme,
                ui.memory(|m| m.has_focus(keyboard::locations())),
            );
            if std::mem::take(&mut self.browser.scroll_location) {
                resp.scroll_to_me(None);
            }
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(rect, 0., theme.foreground.gamma_multiply(0.07));
        }
        let tint = theme.foreground;
        let mut r = rect.shrink2(Vec2::new(6., 0.));
        let icon = match tab {
            Visualizers => Icon::GridView,
            Presets => Icon::ListView,
            Media => Icon::Media,
            Colors => Icon::Palette,
            User | Projects => Icon::Folder,
            Project => Icon::Save,
            Collection(i) => {
                ui.painter().rect_filled(
                    Rect::from_center_size(rect.left_center() + Vec2::X * 15., Vec2::splat(8.)),
                    2.,
                    color(i),
                );
                r.min.x += 21.;
                text(ui, r, label, tint);
                resp.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label)
                });
                return resp.on_hover_text(format!(
                    "{label} · {}
Drop a row here or press {} to toggle membership. Double-click to rename.",
                    i + 1,
                    i + 1
                ));
            }
        };
        icons::browser_icon(
            ui,
            Rect::from_center_size(rect.left_center() + Vec2::X * 15., Vec2::splat(20.)),
            icon,
            if on { theme.accent } else { theme.muted },
        );
        r.min.x += 21.;
        text(ui, r, label, tint);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
        resp
    }

    pub fn results(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        theme: &AppTheme,
        storage: &Storage,
        media: Option<&Catalog>,
        picking: Option<Kind>,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        let tab = self.browser_tab;
        let query = self.browser.query.trim().to_lowercase();
        let mut body = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("library-rows")
                .max_rect(rect),
        );
        body.set_clip_rect(rect.intersect(ui.clip_rect()));
        let reveal = self.browser.reveal.take();
        self.browser.cursor.begin();
        let scroll = egui::ScrollArea::vertical()
            .id_salt(format!("{tab:?}-{query}"))
            .auto_shrink([false, false]);
        scroll.show(&mut body, |ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            let mut list = Rows {
                ui,
                theme,
                storage,
                manager: self,
                media,
                actions: &mut actions,
                count: 0,
                category: None,
                parent: None,
            };
            if !matches!(tab, Media | Project) {
                list.instruments(&query, reveal);
            }
            if let Some(catalog) = media {
                list.assets(catalog, picking, &query);
            }
            if list.count == 0 {
                egui::Frame::new().inner_margin(12).show(list.ui, |ui| {
                    ui.weak(if !query.is_empty() {
                        "No matches"
                    } else if matches!(tab, Collection(_)) {
                        "Right-click a visualizer, preset or media file to add it here."
                    } else {
                        "Nothing here yet"
                    });
                });
            }
        });
        self.browser.cursor.finish(ui.ctx());
        actions
    }

    pub(crate) fn gradient_browser(&mut self) -> (&mut Cursor, &str) {
        (&mut self.browser.cursor, &self.browser.query)
    }
}

struct Rows<'a> {
    ui: &'a mut egui::Ui,
    theme: &'a AppTheme,
    storage: &'a Storage,
    manager: &'a mut Manager,
    media: Option<&'a Catalog>,
    actions: &'a mut Vec<Action>,
    count: usize,
    category: Option<egui::Id>,
    parent: Option<egui::Id>,
}
impl Rows<'_> {
    fn instruments(&mut self, query: &str, reveal: Option<ModuleKind>) {
        let theme = self.theme;
        let tab = self.manager.browser_tab;
        let storage = self.storage;
        let matches = |s: &str| query.is_empty() || s.to_lowercase().contains(query);
        let include = |id: &str| !matches!(tab,Collection(i) if tags(storage,id)&(1<<i)==0);
        for (category, kinds) in component_groups() {
            let mut group = false;
            for &kind in kinds
                .iter()
                .filter(|&&k| crate::visualizer_catalog::season::creatable(k))
            {
                let id = instrument_key(kind);
                let show_root = matches!(tab, Visualizers | Collection(_))
                    && include(&id)
                    && matches(kind.label());
                let presets: Vec<_> = storage
                    .instrument_presets(kind, None)
                    .into_iter()
                    .filter(|p| {
                        (tab != User || !p.factory())
                            && include(&p.id)
                            && (matches(kind.label()) || matches(&p.name) || matches(&p.note))
                    })
                    .collect();
                if !show_root && presets.is_empty() {
                    continue;
                }
                if !group && tab == Visualizers {
                    let (r, _) = self.ui.allocate_exact_size(
                        Vec2::new(self.ui.available_width(), 25.),
                        Sense::hover(),
                    );
                    let key = self.ui.id().with(category);
                    let header = self.ui.interact(r, key, Sense::click());
                    let mut closed = self.ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
                    self.category = query.is_empty().then_some(header.id);
                    let cursor = &mut self.manager.browser.cursor;
                    let active = query.is_empty() && cursor.register(&header, None, Some(!closed));
                    if query.is_empty() {
                        match cursor.key(&header) {
                            Some(Key::ArrowLeft) => closed = true,
                            Some(Key::ArrowRight) => closed = false,
                            _ if header.clicked() || cursor.enter(&header) => closed = !closed,
                            _ => {}
                        }
                        self.ui.data_mut(|d| d.insert_temp(key, closed));
                    }
                    if reveal.is_some_and(|k| kinds.contains(&k)) {
                        closed = false;
                        self.ui.data_mut(|d| d.remove::<bool>(key));
                    }
                    if query.is_empty() {
                        cursor.set_expanded(&header, !closed);
                    }
                    let hidden = closed && query.is_empty();
                    let hovered = query.is_empty() && header.hovered();
                    if hovered {
                        self.ui
                            .ctx()
                            .set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if active {
                        highlight(
                            self.ui,
                            r,
                            theme,
                            self.ui.memory(|m| m.has_focus(keyboard::results())),
                        );
                    } else {
                        let base = self.ui.visuals().panel_fill;
                        let tint = if hovered { 0.09 } else { 0.035 };
                        self.ui.painter().rect_filled(
                            r,
                            0.,
                            sidebar_blend(base, theme.foreground, tint),
                        );
                    }
                    text(
                        self.ui,
                        r.shrink2(Vec2::new(9., 0.)),
                        category,
                        theme.foreground,
                    );
                    if query.is_empty() {
                        self.ui.painter().text(
                            r.right_center() - Vec2::X * 10.,
                            Align2::RIGHT_CENTER,
                            if hidden { "+" } else { "−" },
                            FontId::proportional(13.),
                            if hovered || active {
                                theme.accent
                            } else {
                                theme.foreground
                            },
                        );
                    }
                    self.count += 1;
                    if hidden {
                        break;
                    }
                    group = true;
                }
                if tab == Visualizers || show_root {
                    if reveal == Some(kind) {
                        self.manager.browser.expanded.insert(id.clone());
                    }
                    let open = self.manager.browser.expanded.contains(&id) || !query.is_empty();
                    let arrow = (tab == Visualizers && !presets.is_empty()).then_some(open);
                    let resp = self.row(&id, kind.label(), arrow, false, None, Some(kind));
                    self.parent = Some(resp.id);
                    if reveal == Some(kind) {
                        resp.scroll_to_me(Some(Align::Min));
                    }
                    resp.dnd_set_drag_payload(DragPayload::Component(kind));
                    let cursor = &mut self.manager.browser.cursor;
                    if resp.double_clicked() || cursor.enter(&resp) {
                        self.actions.push(Action::Add(kind));
                    } else if arrow.is_some() && query.is_empty() {
                        if cursor.key(&resp) == Some(Key::ArrowLeft) || (resp.clicked() && open) {
                            self.manager.browser.expanded.remove(&id);
                        } else if cursor.key(&resp) == Some(Key::ArrowRight) || resp.clicked() {
                            self.manager.browser.expanded.insert(id.clone());
                        }
                        cursor.set_expanded(&resp, self.manager.browser.expanded.contains(&id));
                    }
                    drag_cursor(resp).help_text(format!(
                        "{}\nDouble-click to add or drag to a pane or scene slot. Right-click for collections.",
                        kind.description()
                    ));
                    if tab == Visualizers
                        && query.is_empty()
                        && !self.manager.browser.expanded.contains(&id)
                    {
                        continue;
                    }
                }
                if tab != Visualizers && !presets.is_empty() {
                    heading(self.ui, kind.label(), theme);
                }
                for p in presets {
                    let r = self.row(&p.id, &p.name, None, tab == Visualizers, Some(p), None);
                    r.dnd_set_drag_payload(DragPayload::Preset(p.id.clone()));
                    if r.double_clicked() || self.manager.browser.cursor.enter(&r) {
                        self.actions.push(Action::NewPresetPane(p.id.clone()));
                    }
                    drag_cursor(r).on_hover_text(format!(
                        "{} · {}\n{}\nDouble-click to add a pane. Drag to a scene slot to save a clip.",
                        kind.label(),
                        if p.factory() { "Factory" } else { "User" },
                        p.note
                    ));
                }
            }
        }
    }
    fn assets(&mut self, catalog: &Catalog, picking: Option<Kind>, query: &str) {
        let tab = self.manager.browser_tab;
        let storage = self.storage;
        let matches = |s: &str| query.is_empty() || s.to_lowercase().contains(query);
        let include = |id: &str| !matches!(tab,Collection(i) if tags(storage,id)&(1<<i)==0);
        for (index, image) in catalog.images.iter().enumerate() {
            if !matches(image.image.name()) || picking == Some(Kind::Video) {
                continue;
            }
            let id = format!("embedded:{index}");
            let r = self.row(&id, image.image.name(), None, false, None, None);
            #[cfg(test)]
            self.ui
                .data_mut(|d| d.insert_temp(egui::Id::new(("test-media-image", index)), r.rect));
            self.media(
                r.on_hover_text(if image.placeholder {
                    "Built-in image".into()
                } else {
                    image.locations.join(", ")
                }),
                MediaPayload::Embedded(image.image.clone()),
                picking.is_some(),
            );
        }
        for (kind, label) in [
            (Kind::Image, "Images"),
            (Kind::Video, "Video"),
            (Kind::Audio, "Audio"),
            (Kind::Texture, "Textures"),
        ] {
            if picking.is_some_and(|p| p != kind) {
                continue;
            }
            let mut first = true;
            for file in catalog
                .disk
                .iter()
                .filter(|f| f.kind == kind && matches(&f.name))
            {
                let id = format!("media:{}", file.id);
                if !include(&id) {
                    continue;
                }
                if first {
                    heading(self.ui, label, self.theme);
                    first = false;
                }
                let r = self.row(&id, &file.name, None, false, None, None);

                #[cfg(test)]
                self.ui.data_mut(|d| {
                    d.insert_temp(egui::Id::new(("test-media-disk", &file.id)), r.rect)
                });
                if matches!(kind, Kind::Image | Kind::Video) {
                    self.media(
                        r.clone(),
                        MediaPayload::Disk(file.clone()),
                        picking.is_some(),
                    );
                }

                r.on_hover_text(format!("{} · {:.1} MB", file.name, file.bytes as f64 / 1e6));
            }
        }
        if picking.is_none() {
            for file in catalog.files.iter().filter(|f| matches(&f.name)) {
                self.row(
                    &format!("embedded:{}", file.name),
                    &file.name,
                    None,
                    false,
                    None,
                    None,
                )
                .on_hover_text(format!(
                    "{} · {} KB\n{}",
                    file.kind,
                    file.bytes / 1024,
                    file.locations.join(", ")
                ));
            }
        }
    }

    fn media(&mut self, r: egui::Response, payload: MediaPayload, picking: bool) {
        if picking {
            if r.clicked() || self.manager.browser.cursor.enter(&r) {
                self.actions.push(Action::PickMedia(payload));
            }
        } else {
            r.dnd_set_drag_payload(DragPayload::Media(payload.clone()));
            if r.double_clicked() || self.manager.browser.cursor.enter(&r) {
                self.actions.push(Action::AddMedia(payload));
            }
            drag_cursor(r);
        }
    }
    fn row(
        &mut self,
        id: &str,
        label: &str,
        arrow: Option<bool>,
        nested: bool,
        preset: Option<&Preset>,
        kind: Option<ModuleKind>,
    ) -> egui::Response {
        self.count += 1;
        let ui = &mut self.ui;
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 23.), Sense::hover());
        let resp = ui.interact(rect, ui.id().with(id), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
        let browser = &mut self.manager.browser;
        let active = browser.cursor.register(
            &resp,
            if nested { self.parent } else { self.category },
            arrow.filter(|_| browser.query.trim().is_empty()),
        );
        if active {
            highlight(
                ui,
                rect,
                self.theme,
                ui.memory(|m| m.has_focus(keyboard::results())),
            );
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(rect, 0., self.theme.foreground.gamma_multiply(0.07));
        }
        let mut r = rect.shrink2(Vec2::new(8., 0.));
        if self.manager.browser_tab == Visualizers {
            if let Some(open) = arrow {
                let c = r.left_center() + Vec2::X * 4.;
                let triangle = if open {
                    [[-4., -2.], [4., -2.], [0., 3.]]
                } else {
                    [[-2., -4.], [3., 0.], [-2., 4.]]
                };
                ui.painter().add(egui::Shape::convex_polygon(
                    triangle.map(|v| c + Vec2::from(v)).to_vec(),
                    self.theme.muted,
                    Stroke::NONE,
                ));
            }
            r.min.x += if nested { 45. } else { 14. };
        }
        if let Some(kind) = kind {
            let tile = Rect::from_center_size(r.left_center() + Vec2::X * 8., Vec2::splat(16.));
            ui.painter()
                .rect_filled(tile, 2., self.theme.foreground.gamma_multiply(0.07));
            icons::browser_icon(ui, tile, kind.icon(), self.theme.foreground);
            r.min.x += 21.;
        }
        let mask = tags(self.storage, id);
        if let Collection(i) = self.manager.browser_tab
            && (active || resp.contains_pointer())
        {
            let remove =
                Rect::from_center_size(rect.right_center() - Vec2::X * 12., Vec2::splat(20.));
            let button = ui.interact(remove, resp.id.with("untag"), Sense::click());
            icons::paint(
                ui,
                remove,
                Icon::Close,
                if button.hovered() {
                    self.theme.foreground
                } else {
                    self.theme.muted
                },
            );
            if button
                .on_hover_text(format!("Remove from {}", name(self.storage, i)))
                .clicked()
            {
                self.actions.push(Action::Tag(id.into(), i));
            }
            r.max.x -= 18.;
        }
        for i in 0..7 {
            if mask & (1 << i) != 0 {
                r.max.x -= 9.;
                ui.painter().rect_filled(
                    Rect::from_center_size(
                        Pos2::new(r.right() + 4., r.center().y),
                        Vec2::splat(6.),
                    ),
                    1.,
                    color(i),
                );
            }
        }
        text(
            ui,
            r,
            label,
            if self.manager.instrument_id.as_deref() == Some(id) {
                self.theme.accent
            } else if nested && preset.is_some_and(Preset::factory) {
                self.theme.muted
            } else {
                self.theme.foreground
            },
        );
        if !id.starts_with("embedded:") {
            let collection = if let Collection(i) = self.manager.browser_tab {
                Some(i)
            } else {
                None
            };
            if let Some(key) = browser.cursor.key(&resp) {
                let number = [
                    Key::Num1,
                    Key::Num2,
                    Key::Num3,
                    Key::Num4,
                    Key::Num5,
                    Key::Num6,
                    Key::Num7,
                ]
                .iter()
                .position(|k| *k == key);
                if let Some(i) = number
                    && self.storage.browser.removed & (1 << i) == 0
                {
                    self.actions.push(Action::Tag(id.into(), i as u8));
                } else if matches!(key, Key::Delete | Key::Backspace)
                    && let Some(i) = collection
                {
                    self.actions.push(Action::Tag(id.into(), i));
                } else if let Some(p) = preset.filter(|p| !p.factory()) {
                    match key {
                        Key::F2 | Key::R => {
                            self.manager.rename = Some((id.into(), p.name.clone(), p.note.clone()))
                        }
                        Key::Delete | Key::Backspace => self.manager.delete = Some(id.into()),
                        _ => {}
                    }
                }
            }
            crate::dropdown::context_popup(ui, egui::Popup::context_menu(&resp)).show(|ui| {
                ui.spacing_mut().item_spacing.y = 3.;
                if let Some(i) = collection {
                    if ui
                        .button(format!("Remove from {}", name(self.storage, i)))
                        .clicked()
                    {
                        self.actions.push(Action::Tag(id.into(), i));
                        ui.close();
                    }
                    ui.separator();
                }
                if let Some(p) = preset {
                    if ui.button("Add in new pane").clicked() {
                        self.actions.push(Action::NewPresetPane(id.into()));
                        ui.close();
                    }
                    if ui.button("Replace selected pane").clicked() {
                        self.actions.push(Action::ReplacePreset(id.into()));
                        ui.close();
                    }
                    if p.shareable() && ui.button("Export preset…").clicked() {
                        self.actions.push(Action::ExportInstrument(id.into()));
                        ui.close();
                    }
                    if !p.factory() {
                        if ui.button("Rename or edit note…").clicked() {
                            self.manager.rename =
                                Some((p.id.clone(), p.name.clone(), p.note.clone()));
                            ui.close();
                        }
                        if ui.button("Delete preset…").clicked() {
                            self.manager.delete = Some(id.into());
                            ui.close();
                        }
                    }
                    ui.separator();
                }
                if let Some(key) = id.strip_prefix("media:")
                    && let Some(asset) = self.storage.browser.media.iter().find(|a| a.id == key)
                    && ui.button("Add to current project").clicked()
                {
                    self.actions.push(Action::Collect(asset.clone()));
                    ui.close();
                }
                if let Some(key) = id.strip_prefix("media:")
                    && let Some(asset) =
                        self.media.and_then(|c| c.disk.iter().find(|a| a.id == key))
                    && !self.storage.browser.media.contains(asset)
                    && ui.button("Save to User Library").clicked()
                {
                    self.actions.push(Action::Keep(asset.clone()));
                    ui.close();
                }
                ui.weak("Collections");
                for i in 0..7 {
                    if self.storage.browser.removed & (1 << i) != 0 {
                        continue;
                    }
                    if ui
                        .selectable_label(
                            mask & (1 << i) != 0,
                            RichText::new(format!("{}   {}", i + 1, name(self.storage, i)))
                                .color(color(i)),
                        )
                        .clicked()
                    {
                        self.actions.push(Action::Tag(id.to_owned(), i));
                        ui.close();
                    }
                }
            });
        }
        resp
    }
}
