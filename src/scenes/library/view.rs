use super::*;
use crate::icons::{self, Icon};
use egui::{Align, Color32, FontId, Layout, Pos2, Response, RichText, Sense, Stroke};

const CONTROL_HEIGHT: f32 = 30.0;
const ROW_HEIGHT: f32 = 70.0;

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
        .add_enabled(available.delete, egui::Button::new("Delete…"))
        .clicked()
    {
        *edit = Some(Edit::Delete(key, name.into()));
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
    paint_preview(ui, preview, scene, key, textures);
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
) {
    ui.painter()
        .rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
    if let Some(preview) = &scene.preview {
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
    } else if let Some(layout) = &scene.state.layout {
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
            "Choose Save scene in the Scenes tab to capture a scene and all its mappings."
        } else {
            "Create a scene to get started."
        });
    });
}

/// Performance grid in the Scenes dock.
/// Positions are derived from the ordered scene book; click addresses always use IDs.
impl Library {
    pub(crate) fn launch_grid(
        &mut self,
        ui: &mut egui::Ui,
        book: &Book,
        columns: usize,
    ) -> Option<super::super::Action> {
        use super::super::Action;
        self.prune_textures(book);
        let gap = 1.;
        let columns = columns.clamp(1, (ui.available_width() / 64.).floor().max(1.) as usize);
        let width = ((ui.available_width() + gap) / columns as f32 - gap).max(1.);
        let available = ui.clip_rect().bottom() - ui.cursor().top();
        let visible_rows = ((available + gap) / 98.).round().clamp(2., 5.) as usize;
        let height = ((available + gap) / visible_rows as f32 - gap)
            .floor()
            .clamp(68., 142.);
        let count = (book.scenes.len() + 1).min(crate::scenes::MAX_SCENES);
        let rows = visible_rows.max(count.div_ceil(columns));
        let mut action = None;
        ui.spacing_mut().item_spacing.y = gap;
        for row_index in 0..rows {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for column in 0..columns {
                    let index = row_index * columns + column;
                    let Some(scene) = book.scenes.get(index) else {
                        let new = index == book.scenes.len() && index < crate::scenes::MAX_SCENES;
                        let (rect, response) = ui.allocate_exact_size(
                            Vec2::new(width, height),
                            if new { Sense::click() } else { Sense::hover() },
                        );
                        ui.painter().rect_filled(
                            rect,
                            0.,
                            if new && response.hovered() {
                                ui.visuals().widgets.hovered.bg_fill
                            } else {
                                ui.visuals().extreme_bg_color
                            },
                        );
                        if new {
                            #[cfg(test)]
                            ui.data_mut(|d| d.insert_temp(egui::Id::new("new-scene-pad"), rect));
                            let color = if response.hovered() {
                                ui.visuals().selection.bg_fill
                            } else {
                                ui.visuals().text_color()
                            };
                            icons::paint(
                                ui,
                                Rect::from_center_size(
                                    rect.center() - egui::vec2(0., 9.),
                                    Vec2::splat(18.),
                                ),
                                Icon::Plus,
                                color,
                            );
                            ui.painter().text(
                                rect.center() + egui::vec2(0., 11.),
                                egui::Align2::CENTER_CENTER,
                                "New scene",
                                FontId::proportional(11.),
                                color,
                            );
                            response.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::WidgetType::Button,
                                    true,
                                    "New scene",
                                )
                            });
                            if response.clicked() {
                                action = Some(Action::New);
                            }
                        } else if index < crate::scenes::MAX_SCENES {
                            ui.painter().text(
                                rect.min + Vec2::splat(8.),
                                egui::Align2::LEFT_TOP,
                                format!("{:02}", index + 1),
                                FontId::monospace(10.),
                                ui.visuals().weak_text_color().gamma_multiply(0.55),
                            );
                        }
                        continue;
                    };
                    let key = Selection::Scene(scene.id);
                    let active = scene.id == book.active_scene;
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
                    let response = ui.interact(
                        rect,
                        ui.id().with(("launch-scene", scene.id)),
                        Sense::click_and_drag(),
                    );
                    if ui.is_rect_visible(rect) {
                        let visuals = ui.visuals();
                        let accent = visuals.selection.bg_fill;
                        let color = if active {
                            accent
                        } else if response.hovered() {
                            visuals.widgets.hovered.bg_fill
                        } else {
                            visuals.widgets.inactive.bg_fill
                        };
                        let ink = if active && color.intensity() > 0.5 {
                            Color32::BLACK
                        } else if active {
                            Color32::WHITE
                        } else {
                            visuals.text_color()
                        };
                        let mut header = rect;
                        header.set_height(26.);
                        let mut preview = rect;
                        preview.min.y = header.bottom();
                        paint_preview(ui, preview, scene, key, &mut self.textures);
                        ui.painter().rect_filled(header, 0., color);
                        ui.painter().text(
                            header.left_center() + egui::vec2(6., 0.),
                            egui::Align2::LEFT_CENTER,
                            format!("{:02}", index + 1),
                            FontId::monospace(10.),
                            ink,
                        );
                        let mut title = header;
                        title.min.x += 24.;
                        title.max.x -= if active { 21. } else { 5. };
                        paint_text(ui, title, &scene.display_name(), 12., ink);
                        if active {
                            icons::paint(
                                ui,
                                Rect::from_center_size(
                                    header.right_center() - egui::vec2(11., 0.),
                                    Vec2::splat(12.),
                                ),
                                Icon::Play,
                                ink,
                            );
                        }
                        if active || response.hovered() {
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
                            active,
                            scene.display_name(),
                        )
                    });
                    if response.clicked() {
                        action = Some(Action::Switch(scene.id));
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
                    if let Some(payload) = response.dnd_release_payload::<Selection>()
                        && let Selection::Scene(id) = *payload
                        && let Some(from) = book.scenes.iter().position(|s| s.id == id)
                        && from != index
                    {
                        action = Some(Action::Move(id, index as isize - from as isize));
                    }
                    crate::workspace_ui::drag_cursor(response).help_text(format!(
                        "Launch {} · scene {}\n{}\nDrag to reorder.",
                        scene.name,
                        index + 1,
                        scene.note
                    ));
                }
            });
        }
        action
    }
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
    fn launcher_pads_keep_equal_rows_and_use_scene_ids_after_reorder() {
        let book = book();
        for width in [200.0, 300.0, 420.0] {
            let ctx = egui::Context::default();
            let columns = if width < 350.0 { 2 } else { 4 };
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
                        action = library.launch_grid(ui, &book, columns);
                    },
                );
                output.textures_delta.clear();
                action
            };
            render(&mut library, vec![]);
            let first = pad(&ctx, 1);
            let second = pad(&ctx, 2);
            let next = pad(&ctx, columns as u64 + 1);
            assert_eq!(first.height(), second.height());
            assert_eq!(first.height(), next.height());
            assert!(second.left() > first.right());
            assert!(next.top() > first.bottom());
            assert!(second.right() <= width + 1.0);
            let plus = ctx
                .data(|d| d.get_temp::<Rect>(egui::Id::new("new-scene-pad")))
                .unwrap()
                .center();
            render(
                &mut library,
                vec![egui::Event::PointerMoved(plus), button(plus, true)],
            );
            assert!(matches!(
                render(&mut library, vec![button(plus, false)]),
                Some(super::super::super::Action::New)
            ));
            let to = second.center();
            render(
                &mut library,
                vec![egui::Event::PointerMoved(to), button(to, true)],
            );
            assert!(matches!(
                render(&mut library, vec![button(to, false)]),
                Some(super::super::super::Action::Switch(2))
            ));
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
                Some(super::super::super::Action::Move(1, 1))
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
