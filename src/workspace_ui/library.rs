//! The browser owns browsing state only. Opening a folder, selecting a row or
//! changing a collection must never modify the playing scene.
use super::*;
use crate::media::{Catalog, files::Kind};
use BrowserTab::*;
use egui::{Align2, Pos2};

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
    selected: String,
    focus_search: bool,
    reveal: Option<ModuleKind>,
    rename: Option<(u8, String)>,
}

fn color(i: u8) -> Color32 {
    let [r, g, b] = COLLECTIONS[i as usize].1;
    Color32::from_rgb(r, g, b)
}
fn name(storage: &Storage, i: u8) -> &str {
    let label = &storage.browser.names[i as usize];
    if label.is_empty() {
        COLLECTIONS[i as usize].0
    } else {
        label
    }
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
fn heading(ui: &mut egui::Ui, label: &str, theme: &AppTheme) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.), Sense::hover());
    ui.painter().text(
        r.left_center() + Vec2::new(9., 3.),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.),
        theme.muted,
    );
}
impl Manager {
    pub fn show_media(&mut self) {
        self.browser_tab = Media;
        self.browser.query.clear();
    }
    pub fn search_library(&mut self) {
        self.library_open = true;
        self.browser.focus_search = true;
        if self.browser_tab == Colors {
            self.browser_tab = Visualizers;
        }
    }
    pub fn reveal_instrument(&mut self, kind: ModuleKind) {
        self.library_open = true;
        self.browser_tab = Visualizers;
        self.browser.query.clear();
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
        inspector_style(ui, theme);
        let line = ui.visuals().widgets.noninteractive.bg_stroke;
        ui.painter().rect_filled(rect, 0., theme.panel);
        let mut top = rect;
        top.max.y = top.top() + 38.;
        let mut search =
            ui.new_child(egui::UiBuilder::new().max_rect(top.shrink2(Vec2::new(8., 7.))));
        search.horizontal_centered(|ui| {
            let clear = !self.browser.query.is_empty();
            let field = ui.add_sized(
                [ui.available_width() - if clear { 29. } else { 0. }, 23.],
                egui::TextEdit::singleline(&mut self.browser.query)
                    .hint_text("Search library")
                    .char_limit(96),
            );
            if std::mem::take(&mut self.browser.focus_search) {
                field.request_focus();
            }
            if field.changed() && self.browser_tab == Colors {
                self.browser_tab = Visualizers
            }
            if clear && icons::sized_button(ui, Icon::Close, false, 20., "Clear search").clicked() {
                self.browser.query.clear();
            }
        });
        let mut nav = rect;
        nav.min.y = top.bottom();
        nav.max.x = nav.min.x + if rect.width() < 355. { 99. } else { 126. };
        ui.painter().rect_filled(nav, 0., theme.navigation);
        let mut left = ui.new_child(egui::UiBuilder::new().max_rect(nav).id_salt("locations"));
        left.set_clip_rect(nav.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut left, |ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                heading(ui, "Collections", theme);
                for i in 0..7 {
                    if let Some((index, edit)) = &mut self.browser.rename
                        && *index == i
                    {
                        let field = ui.add_sized(
                            [ui.available_width(), 23.],
                            egui::TextEdit::singleline(edit).char_limit(30),
                        );
                        if field.lost_focus() {
                            if !ui.input(|inp| inp.key_pressed(egui::Key::Escape)) {
                                actions.push(Action::NameCollection(i, edit.trim().to_owned()));
                            }
                            self.browser.rename = None;
                        } else {
                            field.request_focus();
                        }
                        continue;
                    }
                    let label = name(storage, i);
                    let resp = self.location(ui, Collection(i), label, theme);
                    resp.context_menu(|ui| {
                        if ui.button("Rename collection…").clicked() {
                            self.browser.rename = Some((i, label.to_owned()));
                            ui.close();
                        }
                    });
                }
                heading(ui, "Library", theme);
                for (tab, label) in [
                    (Visualizers, "Visualizers"),
                    (Presets, "All Presets"),
                    (Media, "Media"),
                    (Colors, "Gradients"),
                ] {
                    self.location(ui, tab, label, theme);
                }
                heading(ui, "Places", theme);
                self.location(ui, User, "User Library", theme);
                self.location(
                    ui,
                    Project,
                    if nav.width() < 110. {
                        "Project"
                    } else {
                        "Current Project"
                    },
                    theme,
                );
            });
        ui.painter().hline(rect.x_range(), top.bottom(), line);
        for x in [nav.right(), rect.right()] {
            ui.painter().vline(x, nav.y_range(), line);
        }
        (
            Rect::from_min_max(nav.right_top() + Vec2::X, rect.max - Vec2::X * 3.),
            actions,
        )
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
            self.browser_tab = tab;
            self.browser.selected.clear();
            self.browser.query.clear();
        }
        let on = self.browser_tab == tab;
        if on || resp.hovered() {
            ui.painter().rect_filled(
                rect,
                0.,
                if on {
                    theme.accent
                } else {
                    theme.foreground.gamma_multiply(0.08)
                },
            );
        }
        let tint = if on { Color32::BLACK } else { theme.foreground };
        let mut r = rect.shrink2(Vec2::new(8., 0.));
        if let Collection(i) = tab {
            ui.painter().rect_filled(
                Rect::from_center_size(r.left_center() + Vec2::X * 5., Vec2::splat(9.)),
                1.,
                color(i),
            );
            r.min.x += 16.;
        }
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
        actions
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
                let id = format!(
                    "instrument:{}",
                    crate::visualizer_catalog::builtin()
                        .descriptor(kind)
                        .id
                        .as_str()
                );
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
                    let (r, header) = self.ui.allocate_exact_size(
                        Vec2::new(self.ui.available_width(), 25.),
                        Sense::click(),
                    );
                    let key = self.ui.id().with(category);
                    let mut closed = self.ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
                    if header.clicked() {
                        closed = !closed;
                        self.ui.data_mut(|d| d.insert_temp(key, closed));
                    }
                    if reveal.is_some_and(|k| kinds.contains(&k)) {
                        closed = false;
                        self.ui.data_mut(|d| d.remove::<bool>(key));
                    }
                    let hidden = closed && query.is_empty();
                    self.ui.painter().rect_filled(r, 0., theme.navigation);
                    text(self.ui, r.shrink2(Vec2::new(9., 0.)), category, theme.muted);
                    self.ui.painter().text(
                        r.right_center() - Vec2::X * 10.,
                        Align2::RIGHT_CENTER,
                        if hidden { "+" } else { "−" },
                        FontId::proportional(13.),
                        theme.muted,
                    );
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
                    let resp = self.row(&id, kind.label(), arrow, false, None);
                    if reveal == Some(kind) {
                        resp.scroll_to_me(Some(Align::Min));
                    }
                    resp.dnd_set_drag_payload(DragPayload::Component(kind));
                    if resp.double_clicked() {
                        self.actions.push(Action::Add(kind));
                    } else if resp.clicked()
                        && query.is_empty()
                        && !self.manager.browser.expanded.remove(&id)
                    {
                        self.manager.browser.expanded.insert(id.clone());
                    }
                    drag_cursor(resp).help_text(format!(
                        "{}\nDouble-click to add or drag to a pane. Right-click for collections.",
                        kind.description()
                    ));
                    if tab == Visualizers && !open {
                        continue;
                    }
                }
                if tab != Visualizers && !presets.is_empty() {
                    heading(self.ui, kind.label(), theme);
                }
                for p in presets {
                    let r = self.row(&p.id, &p.name, None, tab == Visualizers, Some(p));
                    r.dnd_set_drag_payload(DragPayload::Preset(p.id.clone()));
                    if r.double_clicked() {
                        self.actions.push(Action::NewPresetPane(p.id.clone()));
                    }
                    drag_cursor(r).on_hover_text(format!(
                        "{} · {}\n{}\nDouble-click to add a pane. Drag to the center to replace.",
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
            let r = self.row(&id, image.image.name(), None, false, None);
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
                let r = self.row(&id, &file.name, None, false, None);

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
            if r.clicked() {
                self.actions.push(Action::PickMedia(payload));
            }
        } else {
            r.dnd_set_drag_payload(DragPayload::Media(payload.clone()));
            if r.double_clicked() {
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
    ) -> egui::Response {
        self.count += 1;
        let ui = &mut self.ui;
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 23.), Sense::hover());
        let resp = ui.interact(rect, ui.id().with(id), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
        let browser = &mut self.manager.browser;
        if resp.clicked() || resp.secondary_clicked() {
            browser.selected = id.into();
        }
        let active = browser.selected == id;
        if active || resp.hovered() {
            ui.painter().rect_filled(
                rect,
                0.,
                if active {
                    self.theme.accent.gamma_multiply(0.24)
                } else {
                    self.theme.foreground.gamma_multiply(0.07)
                },
            );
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
            r.min.x += if nested { 29. } else { 15. };
        }
        let mask = tags(self.storage, id);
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
            resp.context_menu(|ui| {
                ui.spacing_mut().item_spacing.y = 3.;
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
                    if ui
                        .selectable_label(
                            mask & (1 << i) != 0,
                            RichText::new(name(self.storage, i)).color(color(i)),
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
