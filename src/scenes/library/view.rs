use super::*;
use crate::icons::{self, Icon};
use egui::{Align, Color32, FontId, Layout, Pos2, Response, RichText, Sense, Stroke};

const PLAYING_BG: Color32 = Color32::from_rgb(30, 40, 34);
const PLAYING_INK: Color32 = Color32::from_rgb(110, 246, 143);
const CONTROL_HEIGHT: f32 = 30.0;
const ROW_HEIGHT: f32 = 70.0;

struct MasterDrag(usize);

enum Edit {
    Rename(Selection, String),
    Delete(Selection, String),
}
#[derive(Clone, Copy)]
struct Availability {
    duplicate: bool,
    edit: bool,
    delete: bool,
    refresh: bool,
    load: bool,
    earlier: bool,
    later: bool,
}
impl Availability {
    fn new(key: Selection, index: usize, book: &Book, presets: &Presets, failed: bool) -> Self {
        let preset = matches!(key, Selection::Preset(_));
        let count = if preset {
            presets.entries.len()
        } else {
            book.scenes.len()
        };
        let edit = !preset || !failed;
        Self {
            duplicate: edit
                && count
                    < if preset {
                        256
                    } else {
                        super::super::MAX_SCENES
                    },
            edit,
            delete: edit && (preset || count > 1),
            refresh: key == Selection::Scene(book.active_scene),
            load: !preset || book.scenes.len() < super::super::MAX_SCENES,
            earlier: edit && index > 0,
            later: edit && index + 1 < count,
        }
    }
}

impl Library {
    pub fn show(&mut self, ui: &mut egui::Ui, rect: Rect, book: &Book) -> Option<Command> {
        self.prune_textures(book);
        let mut command = None;
        let mut edit = None;
        let mut selection = self.selection;
        let list_before = self.list_view;
        let mut page = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("scene-library")
                .layout(Layout::top_down(Align::Min))
                .max_rect(rect.shrink(14.0)),
        );
        page.set_clip_rect(rect);
        let base = ui.visuals().window_fill;
        let text = ui.visuals().text_color();
        let accent = ui.visuals().selection.bg_fill;
        crate::dropdown::popup_style(page.style_mut(), base, text, accent);
        page.visuals_mut().override_text_color = None;
        page.visuals_mut().selection.bg_fill = accent;
        page.visuals_mut().selection.stroke =
            egui::Stroke::new(1.0, ui.visuals().selection.stroke.color);
        page.style_mut().override_font_id = Some(FontId::proportional(12.0));
        page.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
        page.spacing_mut().interact_size.y = CONTROL_HEIGHT;
        page.spacing_mut().button_padding = Vec2::new(7.0, 4.0);
        page.horizontal(|ui| {
            ui.label(RichText::new("Scene library").size(15.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button("Back to workspace")
                    .help_text("Close Library · Escape")
                    .clicked()
                {
                    self.open = false;
                }
            });
        });
        page.separator();
        page.horizontal_wrapped(|ui| {
            let previous = self.preset_tab;
            if ui
                .selectable_label(
                    !self.factory_tab && !self.preset_tab,
                    format!("Project scenes  {}", book.scenes.len()),
                )
                .clicked()
            {
                self.factory_tab = false;
                self.preset_tab = false;
            }
            if ui
                .selectable_label(
                    !self.factory_tab && self.preset_tab,
                    format!("Saved scenes  {}", self.presets.entries.len()),
                )
                .clicked()
            {
                self.factory_tab = false;
                self.preset_tab = true;
            }
            if ui
                .selectable_label(self.factory_tab, "Scene packs")
                .clicked()
            {
                self.factory_tab = true;
            }
            if previous != self.preset_tab {
                self.query.clear();
                selection = if self.preset_tab {
                    self.presets
                        .entries
                        .first()
                        .map(|s| Selection::Preset(s.id))
                } else {
                    Some(Selection::Scene(book.active_scene))
                };
            }
            if self.factory_tab {
                return;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let list = icons::sized_button(
                    ui,
                    Icon::ListView,
                    self.list_view,
                    CONTROL_HEIGHT,
                    "List view",
                );
                list.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "List view")
                });
                if list.clicked() {
                    self.list_view = true;
                }
                let grid = icons::sized_button(
                    ui,
                    Icon::GridView,
                    !self.list_view,
                    CONTROL_HEIGHT,
                    "Grid view",
                );
                grid.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Grid view")
                });
                if grid.clicked() {
                    self.list_view = false;
                }
                let width = (ui.available_width() - 12.0).min(240.0);
                if width >= 92.0 {
                    ui.add_sized(
                        [width, CONTROL_HEIGHT],
                        egui::TextEdit::singleline(&mut self.query)
                            .hint_text("Search names or notes…"),
                    );
                }
            });
        });
        if self.factory_tab {
            return super::super::packs::show(
                &mut page,
                book.scenes.len() < super::super::MAX_SCENES,
            );
        }
        if self.list_view != list_before
            && let Some(path) = &self.view_path
            && let Err(error) = crate::workspace::atomic_write(
                path,
                if self.list_view { b"true" } else { b"false" },
            )
        {
            self.notice = Some(format!("Could not remember Library view: {error}"));
        }
        page.add_space(4.0);
        let entries = if self.preset_tab {
            &self.presets.entries
        } else {
            &book.scenes
        };
        let selected = selection.and_then(|key| {
            entries
                .iter()
                .enumerate()
                .find(|(_, s)| key == item_key(self.preset_tab, s.id))
                .map(|(i, s)| (key, i, s))
        });
        page.horizontal(|ui| {
            if !self.preset_tab
                && ui
                    .add_enabled(
                        book.scenes.len() < super::super::MAX_SCENES,
                        egui::Button::new("+ New scene"),
                    )
                    .clicked()
            {
                command = Some(Command::New);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let load = selected.is_some_and(|(key, i, _)| {
                    Availability::new(key, i, book, &self.presets, self.load_failed).load
                });
                if ui
                    .add_enabled(
                        load,
                        egui::Button::new(
                            RichText::new("Load scene").color(ui.visuals().selection.stroke.color),
                        )
                        .fill(ui.visuals().selection.bg_fill),
                    )
                    .clicked()
                    && let Some((key, _, _)) = selected
                {
                    command = Some(Command::Load(key));
                }
                ui.add_enabled_ui(selected.is_some(), |ui| {
                    let button = ui.button("More  ···");
                    crate::dropdown::context_popup(ui, egui::Popup::menu(&button)).show(|ui| {
                        if let Some((key, index, scene)) = selected {
                            edit_menu(
                                ui,
                                key,
                                index,
                                &scene.name,
                                Availability::new(
                                    key,
                                    index,
                                    book,
                                    &self.presets,
                                    self.load_failed,
                                ),
                                &mut command,
                                &mut edit,
                            );
                        }
                    });
                });
                if let Some((_, _, scene)) = selected {
                    let width = (ui.available_width() - 16.0).clamp(1.0, 300.0);
                    ui.add_sized(
                        [width, CONTROL_HEIGHT],
                        egui::Label::new(
                            RichText::new(&scene.name).color(ui.visuals().weak_text_color()),
                        )
                        .truncate(),
                    );
                }
            });
        });
        if let Some(notice) = &self.notice {
            page.add_space(6.0);
            page.label(
                RichText::new(notice)
                    .small()
                    .color(page.visuals().weak_text_color()),
            );
        }
        page.add_space(4.0);
        let body = Rect::from_min_max(
            page.cursor().min,
            egui::pos2(page.max_rect().right(), page.max_rect().bottom() - 32.0),
        );
        let mut body_ui = page.new_child(
            egui::UiBuilder::new()
                .id_salt("scene-library-body")
                .layout(Layout::top_down(Align::Min))
                .max_rect(body),
        );
        body_ui.set_clip_rect(body.intersect(rect));
        let query = self.query.trim().to_lowercase();
        let visible: Vec<_> = entries
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                s.name.to_lowercase().contains(&query) || s.note.to_lowercase().contains(&query)
            })
            .collect();
        let results = visible.len();
        if self.list_view {
            list_header(&mut body_ui);
        }
        egui::ScrollArea::vertical()
            .id_salt(("scene-library-scroll", self.preset_tab, self.list_view))
            .auto_shrink([false, false])
            .show(&mut body_ui, |ui| {
                if visible.is_empty() {
                    empty_state(ui, self.preset_tab, !query.is_empty());
                } else {
                    let columns = if self.list_view {
                        1
                    } else {
                        ((ui.available_width() + 8.0) / 205.0).floor().max(1.0) as usize
                    };
                    let width =
                        (ui.available_width() - 8.0 * (columns - 1) as f32) / columns as f32;
                    for row in visible.chunks(columns) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            for (index, scene) in row {
                                let key = item_key(self.preset_tab, scene.id);
                                let active = key == Selection::Scene(book.active_scene)
                                    || (self.preset_tab
                                        && book.current().is_some_and(|current| {
                                            current.name == scene.name
                                                && current
                                                    .preset
                                                    .as_ref()
                                                    .is_some_and(|p| p.id == scene.id)
                                        }));
                                let response = draw_item(
                                    ui,
                                    Item {
                                        scene,
                                        index: *index,
                                        key,
                                        selected: selection == Some(key),
                                        active,
                                    },
                                    width,
                                    self.list_view,
                                    &mut self.textures,
                                );
                                #[cfg(test)]
                                ui.data_mut(|d| {
                                    d.insert_temp(
                                        egui::Id::new(("library-item-rect", key)),
                                        response.rect,
                                    )
                                });
                                if response.clicked() || response.secondary_clicked() {
                                    selection = Some(key);
                                }
                                let available = Availability::new(
                                    key,
                                    *index,
                                    book,
                                    &self.presets,
                                    self.load_failed,
                                );
                                if response.double_clicked() && available.load {
                                    command = Some(Command::Load(key));
                                }
                                crate::dropdown::context_popup(
                                    ui,
                                    egui::Popup::context_menu(&response),
                                )
                                .show(|ui| {
                                    edit_menu(
                                        ui,
                                        key,
                                        *index,
                                        &scene.name,
                                        available,
                                        &mut command,
                                        &mut edit,
                                    )
                                });
                                if query.is_empty() && available.edit {
                                    let response = crate::workspace_ui::drag_cursor(response);
                                    if response.drag_started() {
                                        response.dnd_set_drag_payload(key);
                                    }
                                    let after = ui.input(|i| {
                                        i.pointer.interact_pos().is_some_and(|p| {
                                            if self.list_view {
                                                p.y >= response.rect.center().y
                                            } else {
                                                p.x >= response.rect.center().x
                                            }
                                        })
                                    });
                                    if let Some(source) = response.dnd_hover_payload::<Selection>()
                                        && *source != key
                                    {
                                        let rect = response.rect;
                                        let points = if self.list_view {
                                            let y = if after {
                                                rect.bottom() + 2.0
                                            } else {
                                                rect.top() - 2.0
                                            };
                                            [
                                                egui::pos2(rect.left(), y),
                                                egui::pos2(rect.right(), y),
                                            ]
                                        } else {
                                            let x = if after {
                                                rect.right() + 6.0
                                            } else {
                                                rect.left() - 6.0
                                            };
                                            [
                                                egui::pos2(x, rect.top()),
                                                egui::pos2(x, rect.bottom()),
                                            ]
                                        };
                                        ui.painter().line_segment(
                                            points,
                                            Stroke::new(2.0, ui.visuals().selection.bg_fill),
                                        );
                                    }
                                    if let Some(source) =
                                        response.dnd_release_payload::<Selection>()
                                    {
                                        command = Some(Command::Reorder(
                                            *source,
                                            *index + usize::from(after),
                                        ));
                                    }
                                }
                            }
                        });
                        ui.add_space(if self.list_view { 4.0 } else { 8.0 });
                    }
                }
            });
        let footer = Rect::from_min_max(
            egui::pos2(body.left(), body.bottom() + 8.0),
            page.max_rect().max,
        );
        ui.painter().text(
            footer.left_center(),
            egui::Align2::LEFT_CENTER,
            format!(
                "{results} {}{}",
                if self.preset_tab { "presets" } else { "scenes" },
                if query.is_empty() { "" } else { " found" }
            ),
            FontId::proportional(12.0),
            ui.visuals().weak_text_color(),
        );
        if footer.width() > 560.0 {
            ui.painter().text(
                footer.right_center(),
                egui::Align2::RIGHT_CENTER,
                "Double-click to load · Drag to reorder · Right-click for actions",
                FontId::proportional(12.0),
                ui.visuals().weak_text_color(),
            );
        }
        self.selection = selection;
        if let Some(edit) = edit {
            self.dialog = Some(match edit {
                Edit::Rename(key, name) => {
                    self.focus_dialog = true;
                    Dialog::Rename(key, name)
                }
                Edit::Delete(key, name) => Dialog::Delete(key, name),
            });
        }
        if self.dialog.is_none()
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.open = false;
        }
        command
    }
}
fn item_key(preset: bool, id: u64) -> Selection {
    if preset {
        Selection::Preset(id)
    } else {
        Selection::Scene(id)
    }
}
fn edit_menu(
    ui: &mut egui::Ui,
    key: Selection,
    index: usize,
    name: &str,
    available: Availability,
    command: &mut Option<Command>,
    edit: &mut Option<Edit>,
) {
    if ui
        .add_enabled(available.load, egui::Button::new("Load scene"))
        .clicked()
    {
        *command = Some(Command::Load(key));
        ui.close();
    }
    if ui
        .add_enabled(available.duplicate, egui::Button::new("Duplicate"))
        .clicked()
    {
        *command = Some(Command::Duplicate(key));
        ui.close();
    }
    if ui
        .add_enabled(available.edit, egui::Button::new("Rename…"))
        .clicked()
    {
        *edit = Some(Edit::Rename(key, name.into()));
        ui.close();
    }
    if matches!(key, Selection::Scene(_))
        && ui
            .add_enabled(available.refresh, egui::Button::new("Refresh preview"))
            .help_text(
                "Capture the active scene. Load another scene before refreshing its preview.",
            )
            .clicked()
    {
        *command = Some(Command::Refresh);
        ui.close();
    }
    crate::dropdown::menu_separator(ui);
    if ui
        .add_enabled(available.earlier, egui::Button::new("Move earlier"))
        .clicked()
    {
        *command = Some(Command::Reorder(key, index - 1));
        ui.close();
    }
    if ui
        .add_enabled(available.later, egui::Button::new("Move later"))
        .clicked()
    {
        *command = Some(Command::Reorder(key, index + 2));
        ui.close();
    }
    crate::dropdown::menu_separator(ui);
    if ui
        .add_enabled(
            available.delete,
            egui::Button::new(if matches!(key, Selection::Preset(_)) {
                "Delete…"
            } else {
                "Delete"
            }),
        )
        .clicked()
    {
        match key {
            Selection::Scene(_) => *command = Some(Command::Delete(key)),
            Selection::Preset(_) => *edit = Some(Edit::Delete(key, name.into())),
        }
        ui.close();
    }
}
fn macro_count(scene: &Scene) -> usize {
    scene.state.macros.as_ref().map_or(0, |m| {
        m.all_slots().filter(|s| s.parameter.is_some()).count()
    })
}
fn component_names(scene: &Scene) -> String {
    scene.state.layout.as_ref().map_or_else(
        || "Empty scene".into(),
        |layout| {
            layout
                .ids()
                .into_iter()
                .filter_map(|i| scene.state.panes.get(i))
                .map(|p| p.kind.label())
                .collect::<Vec<_>>()
                .join(", ")
        },
    )
}
struct Item<'a> {
    scene: &'a Scene,
    index: usize,
    key: Selection,
    selected: bool,
    active: bool,
}
fn draw_item(
    ui: &mut egui::Ui,
    item: Item<'_>,
    width: f32,
    list: bool,
    textures: &mut HashMap<Selection, PreviewTexture>,
) -> Response {
    let Item {
        scene,
        index,
        key,
        selected,
        active,
    } = item;
    let height = if list {
        ROW_HEIGHT
    } else {
        (width - 16.0) * 0.5625 + 92.0
    };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
    let response = ui.interact(
        rect,
        ui.id().with(("library-card", key)),
        Sense::click_and_drag(),
    );
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let base = ui.visuals().widgets.inactive.bg_fill;
    let fill = if response.hovered() {
        ui.visuals().widgets.hovered.bg_fill
    } else {
        base
    };
    ui.painter().rect_filled(rect, 3.0, fill);
    ui.painter().rect_stroke(
        rect,
        3.0,
        ui.visuals().widgets.inactive.bg_stroke,
        egui::StrokeKind::Inside,
    );
    if selected || active {
        ui.painter().rect_stroke(
            rect,
            3.0,
            Stroke::new(
                if selected { 1.5 } else { 1.0 },
                ui.visuals().selection.bg_fill,
            ),
            egui::StrokeKind::Inside,
        );
    }
    let preview = if list {
        Rect::from_min_size(rect.min + egui::vec2(40.0, 8.0), egui::vec2(92.0, 52.0))
    } else {
        Rect::from_min_size(
            rect.min + Vec2::splat(8.0),
            egui::vec2(width - 16.0, (width - 16.0) * 0.5625),
        )
    };
    paint_preview(ui, preview, scene, key, textures, false);
    let muted = ui.visuals().weak_text_color();
    if list {
        ui.painter().text(
            egui::pos2(rect.left() + 18.0, rect.center().y),
            egui::Align2::CENTER_CENTER,
            format!("{:02}", index + 1),
            FontId::proportional(12.0),
            muted,
        );
        let name_left = rect.left() + 146.0;
        let detailed = width >= 740.0;
        let name_right = if detailed {
            rect.right() - 360.0
        } else {
            rect.right() - 80.0
        };
        paint_text(
            ui,
            Rect::from_min_max(
                egui::pos2(name_left, rect.top() + 12.0),
                egui::pos2(name_right, rect.top() + 34.0),
            ),
            &scene.display_name(),
            14.0,
            ui.visuals().text_color(),
        );
        paint_text(
            ui,
            Rect::from_min_max(
                egui::pos2(name_left, rect.top() + 37.0),
                egui::pos2(name_right, rect.bottom() - 8.0),
            ),
            &if scene.note.is_empty() {
                component_names(scene)
            } else {
                format!(
                    "{} · {}",
                    component_names(scene),
                    scene.note.lines().next().unwrap_or_default()
                )
            },
            12.0,
            muted,
        );
        if detailed {
            for (offset, count) in [
                (310.0, scene.state.signals.channels.len()),
                (210.0, macro_count(scene)),
            ] {
                ui.painter().text(
                    egui::pos2(rect.right() - offset, rect.center().y),
                    egui::Align2::CENTER_CENTER,
                    count.to_string(),
                    FontId::proportional(13.0),
                    muted,
                );
            }
        }
        if active {
            badge(
                ui,
                Rect::from_center_size(
                    egui::pos2(rect.right() - 51.0, rect.center().y),
                    egui::vec2(66.0, 22.0),
                ),
                "Active",
            );
        }
    } else {
        let title = Rect::from_min_max(
            egui::pos2(rect.left() + 12.0, preview.bottom() + 11.0),
            egui::pos2(rect.right() - 12.0, preview.bottom() + 33.0),
        );
        paint_text(
            ui,
            title,
            &format!("{:02}  {}", index + 1, scene.display_name()),
            14.0,
            ui.visuals().text_color(),
        );
        paint_text(
            ui,
            title.translate(egui::vec2(0.0, 24.0)),
            &component_names(scene),
            12.0,
            muted,
        );
        paint_text(
            ui,
            title.translate(egui::vec2(0.0, 46.0)),
            &if scene.note.is_empty() {
                format!(
                    "{} signals · {} macros",
                    scene.state.signals.channels.len(),
                    macro_count(scene)
                )
            } else {
                scene.note.lines().next().unwrap_or_default().to_owned()
            },
            12.0,
            muted,
        );
        if active {
            badge(
                ui,
                Rect::from_min_size(preview.min + Vec2::splat(8.0), egui::vec2(66.0, 22.0)),
                "Active",
            );
        }
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .help_text(format!(
            "{}\n{}{}\nDouble-click to load this scene.",
            scene.name,
            component_names(scene),
            if scene.note.is_empty() {
                String::new()
            } else {
                format!("\n{}", scene.note)
            }
        ))
}
fn paint_preview(
    ui: &egui::Ui,
    rect: Rect,
    scene: &Scene,
    key: Selection,
    textures: &mut HashMap<Selection, PreviewTexture>,
    clip_only: bool,
) {
    let single = (clip_only
        && matches!(
            scene.state.layout,
            Some(crate::workspace::Tile::Split { .. })
        ))
    .then(|| crate::workspace::Tile::Pane(scene.clip_index()));
    ui.painter()
        .rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
    if single.is_none()
        && let Some(preview) = &scene.preview
    {
        if textures.get(&key).is_some_and(|t| !t.matches(preview)) {
            textures.remove(&key);
        }
        let texture = textures.entry(key).or_insert_with(|| PreviewTexture {
            rgb: preview.rgb.clone(),
            width: preview.width,
            height: preview.height,
            handle: ui.ctx().load_texture(
                format!(
                    "scene-preview-{}-{}",
                    matches!(key, Selection::Preset(_)),
                    scene.id
                ),
                preview.image(),
                Default::default(),
            ),
        });
        let size = egui::vec2(preview.width as f32, preview.height as f32);
        let fit = (rect.width() / size.x).min(rect.height() / size.y);
        ui.painter().image(
            texture.handle.id(),
            Rect::from_center_size(rect.center(), size * fit),
            Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    } else if let Some(layout) = single.as_ref().or(scene.state.layout.as_ref()) {
        ui.painter()
            .rect_filled(rect, 3.0, scene.state.background.sample([0.5, 0.5]));
        let (leaves, _) = layout.geometry_with_gaps(rect.shrink(5.0), false);
        for (index, pane_rect) in leaves {
            let pane_rect = pane_rect.shrink(1.0);
            if let Some(pane) = scene.state.panes.get(index)
                && pane_rect.width() >= 4.0
                && pane_rect.height() >= 4.0
            {
                let color = pane
                    .layer
                    .and_then(|layer| layer.color)
                    .map_or(ui.visuals().selection.bg_fill, |[r, g, b]| {
                        Color32::from_rgb(r, g, b)
                    });
                let background = scene.state.background.sample([0.5, 0.5]);
                let brightness = 0.2126 * f32::from(background.r())
                    + 0.7152 * f32::from(background.g())
                    + 0.0722 * f32::from(background.b());
                let ink = color.lerp_to_gamma(
                    if brightness > 140.0 {
                        Color32::BLACK
                    } else {
                        Color32::WHITE
                    },
                    0.40,
                );
                ui.painter()
                    .rect_filled(pane_rect, 2.0, color.gamma_multiply(0.15));
                ui.painter().rect_stroke(
                    pane_rect,
                    2.0,
                    Stroke::new(1., color.gamma_multiply(0.45)),
                    egui::StrokeKind::Inside,
                );
                let size = pane_rect.width().min(pane_rect.height()).min(28.0) - 2.0;
                if size >= 8.0 {
                    icons::paint(
                        ui,
                        Rect::from_center_size(pane_rect.center(), Vec2::splat(size)),
                        pane.kind.icon(),
                        ink,
                    );
                }
            }
        }
    } else {
        icons::paint(
            ui,
            Rect::from_center_size(rect.center(), Vec2::splat(rect.height().min(22.0))),
            Icon::GridView,
            ui.visuals().weak_text_color(),
        );
    }
}
fn badge(ui: &egui::Ui, rect: Rect, label: &str) {
    ui.painter()
        .rect_filled(rect, 5.0, ui.visuals().extreme_bg_color);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.0),
        ui.visuals().selection.bg_fill,
    );
}
fn paint_text(ui: &egui::Ui, rect: Rect, text: &str, size: f32, color: Color32) {
    let mut job = egui::text::LayoutJob::simple(
        text.into(),
        FontId::proportional(size),
        color,
        rect.width().max(1.0),
    );
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let galley = ui.painter().layout_job(job);
    ui.painter()
        .with_clip_rect(rect.intersect(ui.clip_rect()))
        .galley(
            rect.left_center() - egui::vec2(0.0, galley.size().y * 0.5),
            galley,
            color,
        );
}
fn list_header(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 26.0), Sense::hover());
    let muted = ui.visuals().weak_text_color();
    ui.painter().text(
        rect.min + egui::vec2(146.0, 13.0),
        egui::Align2::LEFT_CENTER,
        "SCENE",
        FontId::proportional(11.0),
        muted,
    );
    if rect.width() >= 740.0 {
        for (offset, label) in [(310.0, "SIGNALS"), (210.0, "MACROS"), (51.0, "STATUS")] {
            ui.painter().text(
                egui::pos2(rect.right() - offset, rect.center().y),
                egui::Align2::CENTER_CENTER,
                label,
                FontId::proportional(11.0),
                muted,
            );
        }
    }
}
fn empty_state(ui: &mut egui::Ui, preset: bool, search: bool) {
    ui.add_space(60.0);
    ui.vertical_centered(|ui| {
        ui.heading(if search {
            "No matching scenes"
        } else {
            "Your preset collection starts here"
        });
        ui.add_space(8.0);
        ui.label(if search {
            "Try another name or clear your search."
        } else if preset {
            "Choose Save scene in Session to capture a scene and all its mappings."
        } else {
            "Create a scene to get started."
        });
    });
}

/// The same coordinates drive the scrolling clips, fixed track headers and Session strips.
#[derive(Clone, Copy)]
pub(crate) struct TrackColumns {
    pub tracks: egui::Rangef,
    pub master: egui::Rangef,
    pub first: f32,
    pub width: f32,
    pub pitch: f32,
}
impl TrackColumns {
    pub fn column(self, index: usize) -> egui::Rangef {
        let x = self.first + index as f32 * self.pitch;
        egui::Rangef::new(x, x + self.width)
    }
}

pub(crate) struct TrackHeader {
    pub visible: bool,
    pub frozen: bool,
    pub pane: Option<usize>,
    pub name: String,
    pub color: Color32,
}

impl Library {
    pub(crate) fn view_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Clip view", |ui| {
            for (view, name) in [
                (GridView::Text, "Text"),
                (GridView::Thumbnails, "Thumbnails"),
                (GridView::Live, "Live preview"),
            ] {
                if ui.selectable_value(&mut self.view, view, name).clicked() {
                    ui.close();
                }
            }
        });
    }

    fn name_field(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        color: Color32,
        response: &Response,
    ) -> Option<super::super::Action> {
        use super::super::Action;
        let edit = self.name_edit.as_mut()?;
        let target = &edit.target;
        let mut field = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("launcher-name", target))
                .max_rect(rect)
                .layout(Layout::top_down(Align::Min)),
        );
        field.set_clip_rect(rect.intersect(ui.clip_rect()));
        let keyboard =
            ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape));
        let save = crate::workspace_ui::inline_name_field(
            &mut field,
            rect,
            &mut edit.draft,
            &mut edit.focus,
            color,
            if matches!(target, NameTarget::Track(_)) {
                80
            } else {
                120
            },
            |name| match target {
                NameTarget::Row(_) if name.trim().is_empty() => true,
                NameTarget::Track(_) => {
                    name.trim().is_empty() || crate::workspace::valid_name(name.trim())
                }
                _ => valid_name(name.trim()),
            },
        )?;
        let edit = self.name_edit.take()?;
        if keyboard {
            response.request_focus();
        }
        if !save {
            return None;
        }
        Some(match edit.target {
            NameTarget::Clip(id) => Action::RenameClip(id, edit.draft),
            NameTarget::Track(id) => Action::RenameTrack(id, edit.draft),
            NameTarget::Row(row) => Action::RenameRow(row, edit.draft),
        })
    }

    pub(crate) fn launch_grid(
        &mut self,
        ui: &mut egui::Ui,
        book: &Launcher,
        headers: &[TrackHeader],
        master: Color32,
        show_rows: bool,
    ) -> (Option<super::super::Action>, Option<TrackColumns>) {
        use super::super::{
            Action, RowCommand,
            launcher::{COLS, ROWS, cell, row},
        };
        self.textures.retain(|key, _| match key {
            Selection::Scene(id) => book.clip(*id).is_some_and(|s| s.preview.is_some()),
            _ => true,
        });
        self.clips.ids.retain(|&id| book.slot_of(id).is_some());
        self.visible.clear();
        self.hovered = None;
        let bounds = ui.available_rect_before_wrap();
        let gap = 2.;
        let header = 28.;
        let master_width = (bounds.width() * 0.16).clamp(120., 164.);
        let area = Rect::from_min_max(
            bounds.min + Vec2::new(0., header + gap),
            bounds.max - Vec2::new(master_width + gap, 0.),
        );
        if area.width() < 32. || area.height() < 8. {
            return (None, None);
        }
        let columns = headers.len();
        let track_area = Rect::from_min_max(bounds.min, area.max);
        let drag_position = ui
            .ctx()
            .pointer_interact_pos()
            .filter(|p| track_area.contains(*p));

        let width = (area.width() / (columns + 1) as f32 - gap).clamp(115., 160.);
        let track_width = columns as f32 * (width + gap);
        let mapping = crate::midi::remote::active(ui);
        let height = if mapping || self.view == GridView::Text {
            24.
        } else {
            // Keep two preview rows usable above the Session strips even on short displays.
            let min_height = 56.;
            let min_rows = if area.height() >= 2. * min_height + gap {
                2.
            } else {
                1.
            };
            let n = (area.height() / 98.).round().clamp(min_rows, 5.);
            ((area.height() + gap) / n - gap)
                .floor()
                .clamp(min_height, 128.)
        };
        let pitch = height + gap;
        let rows = book
            .display_rows()
            .max(self.focus.map_or(0, |(slot, _)| row(slot) + 1))
            .max(self.reveal.map_or(0, |slot| row(slot) + 1))
            .min(ROWS);
        let master_rect = Rect::from_min_max(
            egui::pos2(bounds.right() - master_width, area.top()),
            bounds.max,
        );
        let row_pointer = ui
            .ctx()
            .pointer_interact_pos()
            .filter(|p| master_rect.contains(*p));
        let reveal_row = if show_rows {
            self.reveal_row.take().filter(|&r| r < rows)
        } else {
            None
        };
        let (mut edit_slot, mut edit_track, mut edit_row) = (None, None, None);
        if let Some(edit) = &self.name_edit {
            match &edit.target {
                NameTarget::Clip(id) if show_rows => edit_slot = book.slot_of(*id),
                NameTarget::Track(id) => edit_track = book.column(id),
                NameTarget::Row(r) if show_rows && *r < rows => edit_row = Some(*r),
                _ => (),
            }
            if edit_slot.is_none() && edit_track.is_none() && edit_row.is_none() {
                self.cancel_name_edit();
            }
        }
        let footer = if rows < ROWS { 26. } else { 0. };
        let mut action = None;
        let panel_fill = ui.visuals().panel_fill;
        let divider = ui
            .visuals()
            .extreme_bg_color
            .lerp_to_gamma(ui.visuals().panel_fill, 0.3);
        ui.painter().rect_filled(bounds, 0., divider);
        // Keep thumbnail scroll position when switching to compact MIDI targets.
        let grid_id = if mapping { "midi-grid" } else { "track-grid" };
        let mut board = ui.new_child(egui::UiBuilder::new().max_rect(area).id_salt(grid_id));
        board.set_clip_rect(area.intersect(ui.clip_rect()));
        // The shared horizontal scroll stays live when folded. Save the vertical
        // offset before egui clamps it to zero on the first frame without rows.
        let folded_y = board.id().with("folded-y");
        let mut scroll_area = egui::ScrollArea::both()
            .vscroll(show_rows)
            .min_scrolled_height(0.)
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded);
        if show_rows && let Some(y) = ui.data_mut(|d| d.remove_temp::<f32>(folded_y)) {
            scroll_area = scroll_area.vertical_scroll_offset(y);
        }
        let scroll = scroll_area.show_viewport(&mut board, |ui, viewport| {
            let origin = ui.next_widget_position();
            if let Some(p) = drag_position
                && matches!(
                    egui::DragAndDrop::payload::<crate::workspace_ui::DragPayload>(ui.ctx())
                        .as_deref(),
                    Some(crate::workspace_ui::DragPayload::Mixer(Some(_)))
                )
            {
                // Keep distant destinations reachable while dragging a header.
                let speed =
                    (24. - (p.x - area.left())).max(0.) - (24. - (area.right() - p.x)).max(0.);
                if speed != 0. {
                    let dt = ui.input(|i| i.stable_dt.min(0.05));
                    ui.scroll_with_delta_animation(
                        Vec2::X * speed * 28. * dt,
                        egui::style::ScrollAnimation::none(),
                    );
                    ui.ctx().request_repaint();
                }
            }
            if let Some(p) = row_pointer
                && egui::DragAndDrop::has_payload_of_type::<MasterDrag>(ui.ctx())
                && ui.input(|i| i.pointer.primary_down())
            {
                let edge = 24_f32.min(area.height() / 3.);
                let speed =
                    (edge - (p.y - area.top())).max(0.) - (edge - (area.bottom() - p.y)).max(0.);
                if speed != 0. {
                    let dt = ui.input(|i| i.stable_dt.min(0.05));
                    ui.scroll_with_delta_animation(
                        Vec2::Y * speed * 24. * dt,
                        egui::style::ScrollAnimation::none(),
                    );
                    ui.ctx().request_repaint();
                }
            }
            let full_width =
                (track_width + if columns < COLS { width } else { 0. }).max(area.width());
            ui.set_min_width(full_width);
            if !show_rows {
                // Retain horizontal scrolling for the headers and strips, with no live slots.
                ui.data_mut(|d| {
                    d.get_temp_mut_or_insert_with(folded_y, || viewport.min.y);
                });
                if let Some(c) = edit_track {
                    ui.scroll_to_rect(
                        Rect::from_min_size(
                            origin + Vec2::X * c as f32 * (width + gap),
                            Vec2::new(width, 1.),
                        ),
                        None,
                    );
                }
                return;
            }
            ui.set_min_height(rows as f32 * pitch - gap + footer);
            if let Some(r) = reveal_row {
                let center =
                    origin + Vec2::new(viewport.center().x, r as f32 * pitch + height * 0.5);
                ui.scroll_to_rect_animation(
                    Rect::from_center_size(center, Vec2::new(1., height)),
                    None,
                    egui::style::ScrollAnimation::none(),
                );
            }
            // An inspector rename can target a clip outside the current viewport.
            if self.name_edit.as_ref().is_some_and(|edit| edit.focus) {
                let x = edit_track
                    .or(edit_slot.map(col))
                    .map_or(viewport.center().x, |c| {
                        c as f32 * (width + gap) + width / 2.
                    });
                let y = edit_row
                    .or(edit_slot.map(row))
                    .map_or(viewport.center().y, |r| r as f32 * pitch + height / 2.);
                ui.scroll_to_rect_animation(
                    Rect::from_center_size(origin + Vec2::new(x, y), Vec2::new(width, height)),
                    None,
                    egui::style::ScrollAnimation::none(),
                );
            }
            let drop_area = (columns < COLS).then(|| {
                Rect::from_min_max(
                    egui::pos2(origin.x + track_width, ui.clip_rect().top()),
                    egui::pos2(origin.x + full_width, ui.clip_rect().bottom()),
                )
            });
            if let Some(rect) = drop_area {
                ui.painter().rect_filled(rect, 0., panel_fill);
            }
            let bottom = origin.y + rows as f32 * pitch;
            if bottom < area.bottom() {
                let tail = Rect::from_min_max(
                    egui::pos2(origin.x, bottom),
                    egui::pos2(origin.x + full_width, area.bottom()),
                );
                ui.painter().rect_filled(tail, 0., ui.visuals().panel_fill);
                for end in 1..=columns {
                    ui.painter().vline(
                        origin.x + end as f32 * (width + gap) - gap / 2.,
                        tail.y_range(),
                        Stroke::new(gap, divider),
                    );
                }
                if columns < COLS {
                    let rect =
                        Rect::from_min_max(egui::pos2(origin.x + track_width, bottom), tail.max);
                    let response = ui.interact(rect, ui.id().with("append-below"), Sense::hover());
                    if let Some(a) =
                        clip_drop(ui, &response, rect, columns, book, self.dragged_kind)
                    {
                        action = Some(a);
                    }
                }
            }
            let first = (viewport.min.y / pitch).floor().max(0.) as usize;
            let last = ((viewport.max.y / pitch).ceil() as usize).min(rows);
            for r in 0..rows {
                let y = origin.y + r as f32 * pitch;
                for (c, track) in headers.iter().enumerate() {
                    let index = cell(c, r);
                    let rect = Rect::from_min_size(
                        egui::pos2(origin.x + c as f32 * (width + gap), y),
                        Vec2::new(width, height),
                    );
                    if edit_slot != Some(index)
                        && self.reveal != Some(index)
                        && !ui.is_rect_visible(rect)
                    {
                        continue;
                    }
                    if let Some(a) = self.clip_cell(ui, book, index, rect, track) {
                        action = Some(a);
                    }
                }
                if columns < COLS && (first..last).contains(&r) {
                    let rect = Rect::from_min_size(
                        egui::pos2(origin.x + track_width, y),
                        Vec2::new(full_width - track_width, pitch),
                    );
                    let response =
                        ui.interact(rect, ui.id().with(("add-track", r)), Sense::click());
                    if response.secondary_clicked() {
                        response.request_focus();
                    }
                    crate::dropdown::context_popup(ui, egui::Popup::context_menu(&response))
                        .show(|ui| self.view_menu(ui));
                    #[cfg(test)]
                    ui.data_mut(|d| d.insert_temp(egui::Id::new(("add-track", r)), rect));
                    if let Some(a) = clip_drop(
                        ui,
                        &response,
                        rect,
                        cell(columns, r),
                        book,
                        self.dragged_kind,
                    ) {
                        action = Some(a);
                    }
                }
            }
            if let Some(hint) = drop_area.map(|rect| rect.intersect(ui.clip_rect()))
                && hint.width() > 100.
                && !egui::DragAndDrop::has_any_payload(ui.ctx())
            {
                ui.painter().text(
                    hint.center(),
                    egui::Align2::CENTER_CENTER,
                    "Drop visualizer here",
                    FontId::proportional(11.),
                    ui.visuals().weak_text_color(),
                );
            }
        });
        let offset = scroll.state.offset;
        let layout = TrackColumns {
            tracks: area.x_range(),
            master: master_rect.x_range(),
            first: bounds.left() - offset.x,
            width,
            pitch: width + gap,
        };
        let mut titles = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("track-headers")
                .max_rect(bounds),
        );
        titles.set_clip_rect(
            Rect::from_min_max(bounds.min, egui::pos2(area.right(), area.top()))
                .intersect(ui.clip_rect()),
        );
        if columns < COLS {
            let x = bounds.left() + track_width - offset.x;
            let add = Rect::from_min_max(
                egui::pos2(x, bounds.top()),
                egui::pos2(area.right().max(x + width), area.top()),
            );
            titles.painter().rect_filled(add, 0., panel_fill);
            let resp = titles.interact(add, titles.id().with("new-track"), Sense::hover());
            if let Some(a) = clip_drop(&titles, &resp, add, columns, book, self.dragged_kind) {
                action = Some(a);
            }
        }
        for (c, h) in headers.iter().enumerate() {
            let rect =
                Rect::from_x_y_ranges(layout.column(c), bounds.top()..=bounds.top() + header);
            if edit_track != Some(c) && !titles.is_rect_visible(rect) {
                continue;
            }
            let title = format!("{}  {}", c + 1, h.name);
            if edit_track == Some(c) {
                let response =
                    titles.interact(rect, titles.id().with(("track-header", c)), Sense::click());
                self.track_focus = Some((book.tracks[c].pane.clone(), response.id));
                if let Some(a) = self.name_field(&mut titles, rect, h.color, &response) {
                    action = Some(a);
                }
                continue;
            }
            let mut label = rect;
            if !mapping && h.pane.is_some() {
                label.max.x -= 24.;
            }
            let response = track_title(&titles, rect, label, c, &title, h.color);
            if crate::midi::remote::active(&titles) {
                crate::midi::remote::target(&titles, rect, crate::midi::remote::Target::Select(c));
                continue;
            }
            if let Some(pane) = h.pane {
                let eye = Rect::from_center_size(
                    rect.right_center() - Vec2::new(13., 0.),
                    Vec2::splat(22.),
                );
                let visibility = titles
                    .interact(
                        eye,
                        titles.id().with(("track-eye", &book.tracks[c].pane)),
                        Sense::click(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                let ink = track_ink(h.color);
                if visibility.hovered() || visibility.has_focus() {
                    titles
                        .painter()
                        .rect_filled(eye, 3., ink.gamma_multiply(0.14));
                }
                icons::browser_icon(
                    &titles,
                    eye,
                    Icon::Eye,
                    if h.visible {
                        ink
                    } else {
                        ink.linear_multiply(0.35)
                    },
                );
                #[cfg(test)]
                ui.data_mut(|d| d.insert_temp(egui::Id::new(("scene-track-eye", c)), eye));
                let label = if h.visible { "Hide pane" } else { "Show pane" };
                visibility.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label)
                });
                if visibility.help_text(label).clicked() {
                    action = Some(Action::SetTrackPaneVisible(pane, !h.visible));
                }
            }
            #[cfg(test)]
            ui.data_mut(|d| d.insert_temp(egui::Id::new(("scene-track", c)), rect));
            if response.clicked() || response.secondary_clicked() {
                response.request_focus();
                self.focus = None;
                self.reveal = None;
                self.clips = Default::default();
                self.clear_rows();
                self.track_focus = Some((book.tracks[c].pane.clone(), response.id));
            }
            if response.has_focus() {
                titles.painter().rect_stroke(
                    rect,
                    0.,
                    Stroke::new(2., ui.visuals().text_color()),
                    egui::StrokeKind::Inside,
                );
            }
            crate::dropdown::context_popup(ui, egui::Popup::context_menu(&response)).show(|ui| {
                if let Some(i) = h.pane
                    && ui
                        .button(if h.visible { "Hide pane" } else { "Show pane" })
                        .clicked()
                {
                    action = Some(Action::SetTrackPaneVisible(i, !h.visible));
                    ui.close();
                }
                if let Some(index) = h.pane
                    && ui.button("Rename track").clicked()
                {
                    action = Some(Action::EditTrackName(index));
                    ui.close();
                }
                if ui.button("Delete track").clicked() {
                    action = Some(Action::DeleteTrack(c));
                    ui.close();
                }
                ui.separator();
                self.view_menu(ui);
                crate::dropdown::menu_separator(ui);
                ui.small("Default clip color");
                if let Some(color) = crate::signals::ui::color_palette(ui, h.color) {
                    action = Some(Action::TrackColor(c, Some(color)));
                }
                if ui.button("Automatic color").clicked() {
                    action = Some(Action::TrackColor(c, None));
                    ui.close();
                }
            });
            if let Some(index) = h.pane {
                response.dnd_set_drag_payload(crate::workspace_ui::DragPayload::Mixer(Some(index)));
                if response.double_clicked() {
                    action = Some(Action::EditTrackName(index));
                } else if response.clicked() {
                    action = Some(Action::SelectTrack(index));
                }
            }
            if let Some(a) = clip_drop(
                &titles,
                &response,
                rect,
                cell(c, 0),
                book,
                self.dragged_kind,
            ) {
                action = Some(a);
            }
        }
        // Resolve after all headers have registered their payload so leftward
        // drags get the same guide as rightward drags, even over an empty slot.
        if let Some(pointer) = drag_position
            && let Some(payload) =
                egui::DragAndDrop::payload::<crate::workspace_ui::DragPayload>(ui.ctx())
            && let crate::workspace_ui::DragPayload::Mixer(Some(source)) = *payload
            && let Some(from) = headers.iter().position(|h| h.pane == Some(source))
        {
            let left = area.left() - offset.x - gap / 2.;
            let boundary = (((pointer.x - left) / (width + gap)).round() as usize).min(columns);
            let x =
                (left + boundary as f32 * (width + gap)).clamp(area.left() + 1., area.right() - 1.);
            ui.painter().vline(
                x,
                track_area.y_range(),
                Stroke::new(1.5, ui.visuals().text_color()),
            );
            if ui.input(|i| i.pointer.any_released()) {
                egui::DragAndDrop::clear_payload(ui.ctx());
                if !(from..=from + 1).contains(&boundary) {
                    action = Some(Action::MoveTrack(from, boundary));
                }
            }
        }
        let head = Rect::from_min_size(
            egui::pos2(bounds.right() - master_width, bounds.top()),
            Vec2::new(master_width, header),
        );
        if self.dragged_kind.is_some() && columns < COLS {
            let response = ui.interact(head, ui.id().with("append-track"), Sense::hover());
            #[cfg(test)]
            ui.data_mut(|d| d.insert_temp(egui::Id::new("append-track"), head));
            ui.painter().rect_filled(head, 0., master);
            let ink = if master.intensity() > 0.43 {
                Color32::BLACK
            } else {
                Color32::WHITE
            };
            crate::workspace_ui::strip_title(
                ui,
                head.shrink2(Vec2::new(5., 0.)),
                "+ New track".into(),
                ink,
            );
            if let Some(a) = clip_drop(ui, &response, head, columns, book, self.dragged_kind) {
                action = Some(a);
            }
        } else {
            let mut master_title = head;
            master_title.max.x -= 26.;
            ui.painter().rect_filled(head, 0., master);
            let response = track_title(ui, master_title, master_title, COLS, "Master", master);
            crate::dropdown::context_popup(ui, egui::Popup::context_menu(&response))
                .show(|ui| self.view_menu(ui));
            response.dnd_set_drag_payload(crate::workspace_ui::DragPayload::Mixer(None));
            if response.clicked() {
                action = Some(Action::Master);
            }
            response.on_hover_text("Drag Master onto the canvas to monitor the mix.");
            #[cfg(test)]
            ui.data_mut(|d| d.insert_temp(egui::Id::new("scene-master-header"), head));
        }
        if !show_rows {
            return (action, Some(layout));
        }
        let mut rail = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("row-launch")
                .max_rect(master_rect),
        );
        rail.set_clip_rect(master_rect.intersect(ui.clip_rect()));
        for r in 0..rows {
            let rect = Rect::from_min_size(
                master_rect.min + Vec2::new(0., r as f32 * pitch - offset.y),
                Vec2::new(master_width, height),
            );
            if edit_row != Some(r) && reveal_row != Some(r) && !rail.is_rect_visible(rect) {
                continue;
            }
            let filled = (0..columns).any(|c| book.at_slot(cell(c, r)).is_some());
            let playing = filled
                && headers.iter().enumerate().all(|(c, header)| {
                    let track = &book.tracks[c];
                    match book.at_slot(cell(c, r)) {
                        Some(clip) => track.playing == Some(clip.id) && !header.frozen,
                        None => track.blank,
                    }
                });
            let sense = if edit_row == Some(r) {
                Sense::click()
            } else {
                Sense::click_and_drag()
            };
            if crate::midi::remote::active(&rail) {
                let name = book.master_row(r).map_or("", |m| m.name.as_str());
                mapping_cell(
                    &rail,
                    rect,
                    &format!("▶  {:02}  {name}", r + 1),
                    crate::midi::remote::Target::Row(r),
                );
                continue;
            }
            let resp = rail.interact(rect, rail.id().with(r), sense);
            if reveal_row == Some(r) {
                resp.request_focus();
                self.row_focus = Some((r, resp.id));
                self.track_focus = None;
                self.focus = None;
                self.clips = Default::default();
            }
            #[cfg(test)]
            rail.data_mut(|d| d.insert_temp(egui::Id::new(("launch-row", r)), rect));
            let cue = book.master_row(r);
            let name = cue.map_or("", |cue| cue.name.as_str());
            let color = cue
                .and_then(|cue| cue.color)
                .map(|[r, g, b]| Color32::from_rgb(r, g, b));
            let base = row_fill(ui, r);
            let bg = color.unwrap_or_else(|| {
                if playing {
                    base.lerp_to_gamma(master, 0.28)
                } else if resp.hovered() {
                    ui.visuals().widgets.hovered.bg_fill
                } else {
                    base
                }
            });
            let ink = if color.is_some() {
                if bg.intensity() > 0.43 {
                    Color32::BLACK
                } else {
                    Color32::WHITE
                }
            } else if playing {
                master
            } else if filled || !name.is_empty() {
                ui.visuals().text_color()
            } else {
                ui.visuals().weak_text_color().gamma_multiply(0.5)
            };
            rail.painter().rect_filled(rect, 0., bg);
            let mut transport = rect;
            transport.set_width(24.);
            if playing && color.is_some() {
                rail.painter().rect_filled(transport, 0., PLAYING_BG);
            }
            let icon = if playing && color.is_some() {
                PLAYING_INK
            } else if !filled && cue.is_some() {
                ink.gamma_multiply(0.35)
            } else {
                ink
            };
            icons::paint(
                &rail,
                Rect::from_center_size(transport.center(), Vec2::splat(13.)),
                Icon::Play,
                icon,
            );
            if self.queued_row == Some(r) {
                paint_queued(&rail, transport);
            }
            if edit_row == Some(r) {
                self.row_focus = Some((r, resp.id));
                let mut field = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), 24.));
                field.min.x += 24.;
                if let Some(a) = self.name_field(&mut rail, field, bg, &resp) {
                    action = Some(a);
                }
                continue;
            }
            if !name.is_empty() {
                let mut title = rect;
                title.min.x += 28.;
                title.max.x -= 27.;
                crate::workspace_ui::strip_title(&rail, title, name.to_owned(), ink);
            }
            rail.painter().text(
                rect.right_center() - Vec2::new(7., 0.),
                egui::Align2::RIGHT_CENTER,
                format!("{:02}", r + 1),
                FontId::monospace(12.),
                ink,
            );
            let dragging = resp.drag_started_by(egui::PointerButton::Primary);
            if dragging || resp.clicked() || resp.secondary_clicked() {
                let modifiers = rail.input(|i| i.modifiers);
                let launch = resp.clicked() && !modifiers.shift && !modifiers.command;
                let mut focus = Some(r);
                if resp.clicked() && modifiers.shift {
                    self.row_selection
                        .extend(self.row_focus.map_or(r, |(old, _)| old), r);
                } else if resp.clicked() && modifiers.command {
                    focus = self.row_selection.toggle(r);
                } else if launch || !self.row_selection.rows.contains(&r) {
                    self.row_selection.set(vec![r], r);
                }
                self.track_focus = None;
                self.focus = None;
                self.reveal = None;
                self.clips = Default::default();
                self.row_focus = focus.map(|f| (f, rail.id().with(f)));
                if let Some(f) = focus {
                    rail.memory_mut(|m| m.request_focus(rail.id().with(f)));
                } else {
                    resp.surrender_focus();
                }
                if dragging {
                    resp.dnd_set_drag_payload(MasterDrag(r));
                }
                action = Some(if launch {
                    Action::Row(r)
                } else {
                    Action::SelectRow
                });
            }
            if resp.has_focus() || (resp.hovered() && color.is_some()) {
                rail.painter().rect_stroke(
                    rect,
                    0.,
                    Stroke::new(1., ink),
                    egui::StrokeKind::Inside,
                );
            }
            crate::dropdown::context_popup(&rail, egui::Popup::context_menu(&resp)).show(|ui| {
                let multiple = self.row_selection.rows.len() > 1;
                if !multiple && ui.button("Rename").clicked() {
                    action = Some(Action::EditRowName(r));
                    ui.close();
                }
                let room = book.display_rows() < ROWS;
                for (label, op, enabled) in [
                    (
                        if multiple {
                            "Duplicate rows"
                        } else {
                            "Duplicate row"
                        },
                        RowCommand::Duplicate,
                        room,
                    ),
                    ("Insert empty row below", RowCommand::Insert, room),
                    ("Capture playing clips below", RowCommand::Capture, room),
                    (
                        if multiple { "Cut rows" } else { "Cut row" },
                        RowCommand::Cut,
                        true,
                    ),
                    (
                        if multiple { "Copy rows" } else { "Copy row" },
                        RowCommand::Copy,
                        true,
                    ),
                    (
                        "Paste row below",
                        RowCommand::Paste,
                        room && self.row_clipboard.is_some(),
                    ),
                ] {
                    if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                        action = Some(Action::EditRow(r, op));
                        ui.close();
                    }
                }
                if ui
                    .button(if multiple {
                        "Delete rows"
                    } else {
                        "Delete row"
                    })
                    .clicked()
                {
                    action = Some(Action::DeleteRow(r));
                    ui.close();
                }
                self.view_menu(ui);
                crate::dropdown::menu_separator(ui);
                ui.small("Scene color");
                if let Some(value) = crate::signals::ui::color_palette(ui, color.unwrap_or(master))
                {
                    action = Some(Action::RowColor(r, Some(value)));
                }
                if ui.button("Automatic color").clicked() {
                    action = Some(Action::RowColor(r, None));
                    ui.close();
                }
            });
            let label = if name.is_empty() {
                format!("Row {:02}", r + 1)
            } else {
                format!("{:02} · {name}", r + 1)
            };
            resp.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Button,
                    true,
                    self.row_selection.rows.contains(&r),
                    &label,
                )
            });
            let hint = if filled {
                "Launch row · empty slots clear their tracks"
            } else {
                "Empty row · clear all tracks"
            };
            resp.on_hover_text(format!(
                "{label}\n{hint}\n{}",
                crate::shortcuts::platform_label(
                    "Shift-click for a range · Ctrl-click to toggle\nDrag to move · Option/Alt-drag to copy · Ctrl+D to duplicate and launch"
                )
            ));
        }
        let bottom = master_rect.top() + rows as f32 * pitch - offset.y;
        if bottom < master_rect.bottom() {
            let tail = Rect::from_min_max(egui::pos2(master_rect.left(), bottom), master_rect.max);
            rail.painter()
                .rect_filled(tail, 0., ui.visuals().panel_fill);
            if rows < ROWS {
                let rect = Rect::from_min_size(tail.min, Vec2::new(master_width, footer - gap));
                let add = rail.interact(rect, rail.id().with("add-row"), Sense::click());
                #[cfg(test)]
                rail.data_mut(|d| d.insert_temp(egui::Id::new("add-launch-row"), rect));
                if add.hovered() {
                    rail.painter()
                        .rect_filled(rect, 0., ui.visuals().widgets.hovered.bg_fill);
                }
                rail.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "+ Add row",
                    FontId::proportional(12.),
                    ui.visuals().weak_text_color(),
                );
                if add.clicked() {
                    action = Some(Action::AddRow);
                }
            }
        }
        let body = Rect::from_min_max(area.min, bounds.max);
        let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(body));
        let track_right =
            (area.left() + track_width - offset.x - gap).clamp(area.left(), area.right());
        let track_range = egui::Rangef::new(area.left(), track_right);
        let active_ranges = [track_range, master_rect.x_range()];
        let accent = ui.visuals().selection.bg_fill;
        for &r in &self.row_selection.rows {
            let y = area.top() + r as f32 * pitch - offset.y;
            for range in active_ranges.into_iter().filter(|range| range.span() > 0.) {
                let rect = Rect::from_x_y_ranges(range, y..=y + height);
                painter.rect_filled(rect, 0., accent.gamma_multiply(0.10));
                painter.rect_stroke(rect, 0., Stroke::new(1., accent), egui::StrokeKind::Inside);
            }
        }
        // Resolve after all rows, including when the source scrolled out of view.
        if let Some(drag) = egui::DragAndDrop::payload::<MasterDrag>(ui.ctx())
            && let Some(p) = row_pointer
        {
            let copy = ui.input(|i| i.modifiers.alt);
            ui.ctx().set_cursor_icon(if copy {
                egui::CursorIcon::Copy
            } else {
                egui::CursorIcon::Grabbing
            });
            let top = area.top() - offset.y - gap / 2.;
            let boundary = (((p.y - top) / pitch).round() as usize).min(rows);
            let y = (top + boundary as f32 * pitch).clamp(area.top() + 1., area.bottom() - 1.);
            for range in active_ranges.into_iter().filter(|range| range.span() > 0.) {
                painter.hline(range, y, Stroke::new(2., ui.visuals().text_color()));
            }
            if ui.input(|i| i.pointer.button_released(egui::PointerButton::Primary)) {
                egui::DragAndDrop::clear_payload(ui.ctx());
                action = Some(Action::EditRow(drag.0, RowCommand::Drop { boundary, copy }));
            }
        }
        (action, Some(layout))
    }
    fn clip_cell(
        &mut self,
        ui: &mut egui::Ui,
        book: &Launcher,
        index: usize,
        rect: Rect,
        track: &TrackHeader,
    ) -> Option<super::super::Action> {
        use super::super::{Action, ClipCommand as Cmd, launcher::row};
        let text = self.view == GridView::Text;
        let mut action = None;
        let scene = book.at_slot(index);
        if crate::midi::remote::active(ui) {
            mapping_cell(
                ui,
                rect,
                scene.map_or("■", |s| s.name.as_str()),
                crate::midi::remote::Target::Pad(crate::scenes::launcher::col(index), row(index)),
            );
            return None;
        }
        let editing = scene.is_some_and(|s| {
            self.name_edit
                .as_ref()
                .is_some_and(|edit| edit.target == NameTarget::Clip(s.id))
        });
        let response = ui.interact(
            rect,
            ui.id().with(("scene-slot", index)),
            if scene.is_some() && !editing {
                Sense::click_and_drag()
            } else {
                Sense::click()
            },
        );
        #[cfg(test)]
        ui.data_mut(|d| d.insert_temp(egui::Id::new(("scene-slot", index)), rect));
        if self.reveal == Some(index) {
            response.request_focus();
            response.scroll_to_me(None);
            self.reveal = None;
        }
        let modifiers = ui.input(|i| i.modifiers);
        let modified = modifiers.command || modifiers.shift;
        if editing {
            self.focus = Some((index, response.id));
        } else if response.clicked() {
            if modifiers.shift {
                self.clips.range(book, index, modifiers.command);
            } else if modifiers.command {
                self.clips.toggle(book, index);
            } else {
                self.clips.single(book, index);
            }
        } else if (response.secondary_clicked() || response.drag_started())
            && scene.is_none_or(|s| !self.clips.ids.contains(&s.id))
        {
            self.clips.single(book, index);
        }
        if response.clicked()
            || response.secondary_clicked()
            || response.drag_started()
            || response.has_focus()
        {
            self.track_focus = None;
            self.clear_rows();
            self.focus = Some((index, response.id));
            response.request_focus();
        }
        let Some(scene) = scene else {
            let focused = response.has_focus();
            let accent = ui.visuals().selection.bg_fill;
            let shade = if response.hovered() {
                ui.visuals().widgets.hovered.bg_fill
            } else {
                row_fill(ui, row(index))
            };
            paint_empty(ui, rect, shade, ui.visuals().extreme_bg_color);
            if self.queued.contains(&index) {
                let mut transport = rect;
                transport.set_width(24.);
                paint_queued(ui, transport);
            }
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Button,
                    true,
                    focused,
                    format!("Empty scene slot {}", row(index) + 1),
                )
            });
            if focused || response.dnd_hover_payload::<Selection>().is_some() {
                ui.painter().rect_stroke(
                    rect,
                    0.,
                    Stroke::new(2., accent),
                    egui::StrokeKind::Inside,
                );
            }
            if let Some(capture) = clip_drop(ui, &response, rect, index, book, self.dragged_kind) {
                action = Some(capture);
            }
            if egui::DragAndDrop::has_payload_of_type::<Selection>(ui.ctx())
                && let Some(payload) = response.dnd_release_payload::<Selection>()
                && let Selection::Scene(id) = *payload
            {
                action = Some(if modifiers.alt {
                    Action::CopyTo(id, index)
                } else {
                    Action::Move(id, index)
                });
            }
            {
                crate::dropdown::context_popup(ui, egui::Popup::context_menu(&response)).show(
                    |ui| {
                        self.view_menu(ui);
                        ui.separator();
                        if ui.button("Capture track").clicked() {
                            action = Some(Action::NewAt(index));
                            ui.close();
                        }
                        if ui
                            .add_enabled(self.can_paste(book), egui::Button::new("Paste clip"))
                            .clicked()
                        {
                            action = Some(Action::PasteAt(index));
                            ui.close();
                        }
                    },
                );
            }
            if response.clicked() && !modified && action.is_none() {
                action = Some(Action::LaunchEmpty(index));
            }
            response
                .help_text("Clear this track’s output · Right-click to capture or paste a clip");
            return action;
        };
        let key = Selection::Scene(scene.id);
        let active = book.playing(scene.id) && !track.frozen;
        let transport = Rect::from_min_size(rect.min, Vec2::new(24., rect.height().min(28.)));
        let over_button = response.hover_pos().is_some_and(|p| transport.contains(p));
        let selected = self.clips.ids.contains(&scene.id);
        if editing || ui.is_rect_visible(rect) {
            self.visible.push(scene.id);
            if response.hovered() {
                self.hovered = Some(scene.id);
            }
            let accent = ui.visuals().selection.bg_fill;
            let color = scene.clip_color(track.color);
            let ink = if color.intensity() > 0.43 {
                Color32::BLACK
            } else {
                Color32::WHITE
            };
            let mut header = rect;
            if text {
                ui.painter().rect_filled(rect, 0., color);
            } else {
                header.set_height(28.);
                crate::workspace_ui::strip_surface(ui, rect, color, active);
                let mut preview = rect;
                preview.min.y = header.bottom();
                if self.view == GridView::Live
                    && let Some(&(texture, size)) = self.images.get(&scene.id)
                {
                    ui.painter().rect_filled(preview, 0., Color32::BLACK);
                    crate::output::paint(ui, texture, crate::output::fit(preview, size));
                } else {
                    paint_preview(ui, preview, scene, key, &mut self.textures, true);
                }
            }
            ui.painter().rect_filled(
                transport,
                0.,
                if active {
                    PLAYING_BG
                } else {
                    ink.gamma_multiply(if over_button { 0.22 } else { 0.09 })
                },
            );
            ui.painter().vline(
                transport.right(),
                transport.y_range(),
                Stroke::new(1., ink.gamma_multiply(0.35)),
            );
            icons::paint(
                ui,
                Rect::from_center_size(transport.center(), Vec2::splat(16.)),
                Icon::Play,
                if active { PLAYING_INK } else { ink },
            );
            if self.queued.contains(&index) {
                paint_queued(ui, transport);
            }
            if editing {
                header.min.x += 24.;
                return self.name_field(ui, header, color, &response);
            }
            let mut title = header;
            title.min.x += 30.;
            title.max.x -= 5.;
            crate::workspace_ui::strip_title(ui, title, scene.display_name(), ink);
            if selected {
                ui.painter().rect_stroke(
                    rect,
                    0.,
                    Stroke::new(3., Color32::BLACK),
                    egui::StrokeKind::Inside,
                );
                ui.painter().rect_stroke(
                    rect,
                    0.,
                    Stroke::new(2., ui.visuals().text_color()),
                    egui::StrokeKind::Inside,
                );
            } else if active || response.hovered() || response.has_focus() {
                let accent = if response.has_focus() {
                    ui.visuals().text_color()
                } else {
                    accent
                };
                ui.painter().rect_stroke(
                    rect,
                    0.,
                    Stroke::new(if active { 1.5 } else { 1. }, accent),
                    egui::StrokeKind::Inside,
                );
            }
        }
        #[cfg(test)]
        ui.data_mut(|d| d.insert_temp(egui::Id::new(("launch-rect", scene.id)), rect));
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Button,
                true,
                selected,
                scene.display_name(),
            )
        });
        crate::dropdown::context_popup(ui, egui::Popup::context_menu(&response)).show(|ui| {
            self.view_menu(ui);
            ui.menu_button("Clip color", |ui| {
                if let Some(c) =
                    crate::signals::ui::color_palette(ui, scene.clip_color(track.color))
                {
                    action = Some(Action::Clip(scene.id, Cmd::Color(Some(c))));
                }
                if ui.button("Automatic").clicked() {
                    action = Some(Action::Clip(scene.id, Cmd::Color(None)));
                    ui.close();
                }
            });
            let count = self.clips.ids.len().max(1);
            for (label, op, enabled) in [
                ("Rename", Cmd::Rename, count == 1),
                (
                    "Duplicate",
                    Cmd::Duplicate,
                    book.clips.len() + count <= crate::scenes::launcher::CELLS,
                ),
                ("Cut", Cmd::Cut, true),
                ("Copy", Cmd::Copy, true),
                ("Paste after", Cmd::Paste, self.can_paste(book)),
                (
                    if count > 1 {
                        "Delete selected clips"
                    } else {
                        "Delete"
                    },
                    Cmd::Delete,
                    true,
                ),
            ] {
                if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                    action = Some(Action::Clip(scene.id, op));
                    ui.close();
                }
            }
        });
        if let Some(capture) = clip_drop(ui, &response, rect, index, book, self.dragged_kind) {
            action = Some(capture);
        }
        if response.clicked() && !modified {
            action = Some(Action::Launch(scene.id));
        }
        if response.drag_started() {
            response.dnd_set_drag_payload(key);
        }
        if let Some(payload) = response.dnd_hover_payload::<Selection>()
            && *payload != key
        {
            ui.painter().rect_stroke(
                rect,
                3.0,
                Stroke::new(2.0, ui.visuals().selection.bg_fill),
                egui::StrokeKind::Inside,
            );
        }
        if egui::DragAndDrop::has_payload_of_type::<Selection>(ui.ctx())
            && let Some(payload) = response.dnd_release_payload::<Selection>()
            && let Selection::Scene(id) = *payload
            && id != scene.id
        {
            action = Some(if modifiers.alt {
                Action::CopyTo(id, index)
            } else {
                Action::Move(id, index)
            });
        }
        crate::workspace_ui::drag_cursor(response).help_text(format!(
                        "Launch {} · row {}\n{}\nCmd/Ctrl-click to toggle · Shift-click for a range. Drag vertically to move or swap. Option-drag to duplicate. Right-click to edit.",
                        scene.name,
                        row(index) + 1,
                        scene.note
                    ));
        action
    }
}

fn mapping_cell(ui: &egui::Ui, rect: Rect, label: &str, target: crate::midi::remote::Target) {
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    p.rect_filled(rect, 0., ui.visuals().panel_fill);
    p.text(
        rect.left_center() + Vec2::new(7., 0.),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.),
        ui.visuals().text_color(),
    );
    crate::midi::remote::target(ui, rect, target);
}

fn paint_queued(ui: &egui::Ui, rect: Rect) {
    let color = ui.visuals().selection.bg_fill;
    ui.painter().rect_filled(rect, 0., Color32::from_gray(28));
    icons::paint(
        ui,
        Rect::from_center_size(rect.center(), Vec2::splat(15.)),
        Icon::Clock,
        color,
    );
}
fn row_fill(ui: &egui::Ui, row: usize) -> Color32 {
    let base = ui.visuals().panel_fill;
    if row.is_multiple_of(2) {
        base.lerp_to_gamma(ui.visuals().text_color(), 0.02)
    } else {
        base
    }
}

fn paint_empty(ui: &egui::Ui, rect: Rect, shade: Color32, divider: Color32) {
    ui.painter().rect_filled(rect, 0., shade);
    ui.painter().rect_filled(
        Rect::from_center_size(rect.min + Vec2::new(12., 12.), Vec2::splat(8.)),
        1.,
        divider,
    );
}

fn track_ink(color: Color32) -> Color32 {
    if color.intensity() > 0.43 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

fn track_title(
    ui: &egui::Ui,
    rect: Rect,
    label: Rect,
    column: usize,
    title: &str,
    color: Color32,
) -> Response {
    ui.painter().rect_filled(rect, 0., color);
    crate::workspace_ui::strip_title(
        ui,
        label.shrink2(Vec2::new(8., 0.)),
        title.to_owned(),
        track_ink(color),
    );
    ui.interact(
        rect,
        ui.id().with(("track-header", column)),
        Sense::click_and_drag(),
    )
    .on_hover_and_drag_cursor(egui::CursorIcon::Grab)
}

fn clip_drop(
    ui: &egui::Ui,
    response: &Response,
    rect: Rect,
    position: usize,
    book: &Launcher,
    dragged_kind: Option<crate::modules::ModuleKind>,
) -> Option<crate::scenes::Action> {
    use crate::workspace_ui::DragPayload;
    let payload = response.dnd_hover_payload::<DragPayload>()?;
    use crate::scenes::Action;
    if matches!(*payload, DragPayload::Media(_) | DragPayload::Mixer(_)) {
        return None;
    }
    if ui.input(|i| i.pointer.any_released()) {
        egui::DragAndDrop::clear_payload(ui.ctx());
        return Some(match &*payload {
            DragPayload::Pane(i) => Action::Capture(Some(*i), position),
            DragPayload::Component(kind) => Action::Instrument(*kind, position),
            DragPayload::Preset(id) => Action::InstrumentPreset(id.clone(), position),
            DragPayload::Media(_) | DragPayload::Mixer(_) => return None,
        });
    }
    crate::workspace_ui::drop_hint(
        ui,
        rect,
        match *payload {
            DragPayload::Pane(_) => "Capture in row",
            _ if super::super::launcher::col(position) >= book.tracks.len() => "New track",
            _ if book
                .kind(super::super::launcher::col(position))
                .zip(dragged_kind)
                .is_some_and(|(current, next)| current != next) =>
            {
                "Replace track"
            }
            _ if book.at_slot(position).is_some() => "Overwrite clip",
            _ => "Save clip",
        },
        ui.visuals().selection.bg_fill,
    );
    None
}

#[cfg(test)]
mod grid_tests {
    use super::*;
    use crate::{
        modules::{ModuleKind, ModulePane},
        project::SceneState,
        workspace::Tile,
    };
    fn book() -> Book {
        let state = SceneState {
            background: Default::default(),
            macros: None,
            signals: Default::default(),
            panes: vec![ModulePane::new(ModuleKind::Waterfall).snapshot()],
            layout: Some(Tile::Pane(0)),
            selected_pane: 0,
            analysis: Default::default(),
        };
        let mut book = Book::new(state.clone());
        for index in 2..=6 {
            book.insert(
                format!("Scene {index} · long descriptive name for display"),
                state.clone(),
            )
            .unwrap();
        }
        book.scenes[0].note = "One short note".into();
        book
    }
    fn pad(ctx: &egui::Context, id: u64) -> Rect {
        ctx.data(|d| d.get_temp(egui::Id::new(("launch-rect", id))))
            .unwrap()
    }
    fn button(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        }
    }
    #[test]
    fn launcher_expands_for_sparse_clips_up_to_the_last_saved_slot() {
        use crate::scenes::launcher::{ROWS, cell};
        let clip = book().current().unwrap().as_clip();
        let mut grid = Launcher::default();
        grid.link("instrument");
        assert_eq!(grid.display_rows(), 8);
        for (r, count) in [(7, 9), (42, 44), (ROWS - 1, ROWS)] {
            grid.put(cell(0, r), clip.clone()).unwrap();
            assert_eq!(grid.display_rows(), count);
        }
    }
    #[test]
    fn launcher_pads_keep_equal_rows_and_use_scene_ids_after_reorder() {
        use crate::scenes::launcher::cell;
        let clip = book().current().unwrap().as_clip();
        let mut book = Launcher::default();
        book.link("a");
        book.link("b");
        for i in 0..6 {
            book.put(cell(i % 2, i / 2), clip.clone()).unwrap();
        }
        let headers = ["a", "b"].map(|name| TrackHeader {
            visible: true,
            frozen: false,
            pane: None,
            name: name.into(),
            color: Color32::WHITE,
        });
        for width in [420.0, 640.0, 930.0] {
            let ctx = egui::Context::default();
            let columns = 2;
            let mut library = Library::default();
            let render = |library: &mut Library, events| {
                let mut action = None;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 600.0))),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        action = library
                            .launch_grid(ui, &book, &headers, Color32::GRAY, true)
                            .0;
                    },
                );
                output.textures_delta.clear();
                action
            };
            render(&mut library, vec![]);
            let has_row = |r: usize| {
                ctx.data(|d| {
                    d.get_temp::<Rect>(egui::Id::new(("launch-row", r)))
                        .is_some()
                })
            };
            assert!(has_row(7) && !has_row(8));
            let add = ctx
                .data(|d| d.get_temp::<Rect>(egui::Id::new("add-launch-row")))
                .unwrap()
                .center();
            render(
                &mut library,
                vec![egui::Event::PointerMoved(add), button(add, true)],
            );
            assert!(matches!(
                render(&mut library, vec![button(add, false)]),
                Some(crate::scenes::Action::AddRow)
            ));
            let first = pad(&ctx, 1);
            let second = pad(&ctx, 2);
            let next = pad(&ctx, columns as u64 + 1);
            assert_eq!(first.height(), second.height());
            assert_eq!(first.height(), next.height());
            assert!(second.left() > first.right());
            assert!(next.top() > first.bottom());
            assert!(second.right() <= width + 1.0);
            // The first free slot behaves exactly like every other empty slot,
            // including on a double-click. Focus determines the paste destination.
            library.clips.single(&book, 0);
            for index in [cell(0, 3), cell(0, 3), cell(1, 3), cell(1, 3)] {
                let pos = ctx
                    .data(|d| d.get_temp::<Rect>(egui::Id::new(("scene-slot", index))))
                    .unwrap()
                    .center();
                render(
                    &mut library,
                    vec![egui::Event::PointerMoved(pos), button(pos, true)],
                );
                assert!(
                    matches!(render(&mut library, vec![button(pos, false)]), Some(crate::scenes::Action::LaunchEmpty(s)) if s == index)
                );
                let (slot, widget) = library.focus.unwrap();
                assert_eq!(slot, index);
                assert!(ctx.memory(|m| m.has_focus(widget)));
                assert!(library.clips.ids.is_empty());
            }
            let to = second.center();
            render(
                &mut library,
                vec![egui::Event::PointerMoved(to), button(to, true)],
            );
            assert!(matches!(
                render(&mut library, vec![button(to, false)]),
                Some(super::super::super::Action::Launch(2))
            ));
            let row = ctx
                .data(|d| d.get_temp::<Rect>(egui::Id::new(("launch-row", 0usize))))
                .unwrap()
                .center();
            render(
                &mut library,
                vec![egui::Event::PointerMoved(row), button(row, true)],
            );
            assert!(matches!(
                render(&mut library, vec![button(row, false)]),
                Some(crate::scenes::Action::Row(0))
            ));
            let to = next.center();
            let from = first.center();
            render(
                &mut library,
                vec![egui::Event::PointerMoved(from), button(from, true)],
            );
            render(
                &mut library,
                vec![egui::Event::PointerMoved(from + Vec2::new(20.0, 0.0))],
            );
            render(&mut library, vec![egui::Event::PointerMoved(to)]);
            assert!(matches!(
                render(&mut library, vec![button(to, false)]),
                Some(super::super::super::Action::Move(1, n)) if n==cell(0,1)
            ));
        }
    }
    #[test]
    fn library_cards_keep_uniform_grid_and_fit_narrow_workspace() {
        let book = book();
        for size in [
            Vec2::new(768.0, 700.0),
            Vec2::new(900.0, 680.0),
            Vec2::new(1440.0, 900.0),
        ] {
            let ctx = egui::Context::default();
            let mut library = Library::default();
            library.open(&book);
            for _ in 0..2 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ui| {
                        library.show(ui, ui.max_rect(), &book);
                    },
                );
                output.textures_delta.clear();
            }
            let rect = |id| {
                ctx.data(|d| {
                    d.get_temp::<Rect>(egui::Id::new(("library-item-rect", Selection::Scene(id))))
                })
                .unwrap()
            };
            let first = rect(1);
            let second = rect(2);
            assert_eq!(first.height(), second.height());
            assert!(first.top() >= 0.0 && first.bottom() < size.y);
            assert!(second.left() > first.right());
            for id in 1..=6 {
                let r = rect(id);
                assert!(
                    r.left() >= 0.0 && r.right() <= size.x + 1.0,
                    "{id}: {r:?} at {size:?}"
                );
            }
        }
    }
}
