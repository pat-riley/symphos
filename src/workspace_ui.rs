//! Workspace chrome: a growing component library and one searchable preset browser.
use crate::{
    help::HoverHelp,
    icons::{self, Icon},
    modules::ModuleKind,
    theme::AppTheme,
    workspace::{self, Preset, PresetContent, Storage},
};
use eframe::egui::{self, Align, Color32, FontId, Layout, Rect, RichText, Sense, Stroke, Vec2};

pub const NAV_CONTROL_HEIGHT: f32 = 26.0;
pub const NAV_PADDING: f32 = 8.0;
pub const NAV_HEIGHT: f32 = NAV_CONTROL_HEIGHT + 2.0 * NAV_PADDING;

pub const TOOL_RAIL_WIDTH: f32 = 44.0;
const TOOL_SIZE: f32 = 32.0;

// Package-backed metadata is independent of legacy enum/macro-bank ordering.
fn component_groups() -> &'static [(String, Vec<ModuleKind>)] {
    &crate::visualizer_catalog::builtin().groups
}

pub const LIBRARY_WIDTH: f32 = workspace::default_library_width();

fn sidebar_blend(a: Color32, b: Color32, amount: f32) -> Color32 {
    let channel = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * amount) as u8;
    Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}
pub(crate) fn dock_inset(show_gaps: bool) -> f32 {
    if show_gaps { 8.0 } else { 0.0 }
}

pub fn dock_style(ui: &mut egui::Ui) {
    let panel = ui.visuals().panel_fill;
    let text = ui.visuals().text_color();
    let field = sidebar_blend(panel, egui::Color32::BLACK, 0.32);
    let visuals = ui.visuals_mut();
    visuals.override_text_color = Some(sidebar_blend(text, egui::Color32::WHITE, 0.65));
    visuals.weak_text_color = Some(sidebar_blend(text, egui::Color32::WHITE, 0.15));
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, text.gamma_multiply(0.30));
    visuals.extreme_bg_color = field;
    visuals.widgets.inactive.bg_fill = field;
    visuals.widgets.inactive.weak_bg_fill = field;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, text.gamma_multiply(0.30));
    for widget in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(4);
    }
}

pub fn rounded_content_corners(ui: &egui::Ui, rect: Rect, radius: f32, color: egui::Color32) {
    let radius = radius
        .min(rect.width() * 0.5)
        .min(rect.height() * 0.5)
        .max(0.0);
    let mut mesh = egui::Mesh::default();
    for (corner, direction) in [
        (rect.left_top(), egui::vec2(1.0, 1.0)),
        (rect.right_top(), egui::vec2(-1.0, 1.0)),
        (rect.left_bottom(), egui::vec2(1.0, -1.0)),
        (rect.right_bottom(), egui::vec2(-1.0, -1.0)),
    ] {
        let start = mesh.vertices.len() as u32;
        mesh.colored_vertex(corner, color);
        for i in 0..=12 {
            let angle = std::f32::consts::PI + i as f32 / 12.0 * std::f32::consts::FRAC_PI_2;
            let offset = egui::vec2(radius + radius * angle.cos(), radius + radius * angle.sin());
            mesh.colored_vertex(corner + offset * direction, color);
        }
        for i in 0..12 {
            mesh.add_triangle(start, start + i + 1, start + i + 2);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// Reveal one strip before laying out nested insert editors and their scroll areas.
pub(crate) fn scroll_offset_for_strip(ui: &egui::Ui, salt: &str, index: usize, width: f32) -> f32 {
    let id = ui.make_persistent_id(egui::IdSalt::new(salt));
    let current = egui::scroll_area::State::load(ui.ctx(), id)
        .unwrap_or_default()
        .offset
        .x;
    let left = index as f32 * width;
    let right = left + width;
    let viewport = ui.available_width().max(1.0);
    if left < current || viewport < width {
        left
    } else if right > current + viewport {
        (right - viewport).max(0.0)
    } else {
        current
    }
}

/// Selection changes the neutral body only; channel colors identify the header.
pub(crate) fn strip_background(ui: &egui::Ui, selected: bool) -> Color32 {
    let base = ui.visuals().panel_fill;
    if selected {
        sidebar_blend(base, Color32::WHITE, 0.045)
    } else {
        base
    }
}

pub fn strip_surface(ui: &egui::Ui, rect: Rect, color: egui::Color32, selected: bool) {
    let body = strip_background(ui, selected);
    ui.painter().rect_filled(rect, 0.0, body);
    let header = Rect::from_min_size(rect.min, egui::vec2(rect.width(), 28.0));
    ui.painter().rect_filled(header, 0.0, color);
    let divider = egui::Stroke::new(
        1.0,
        sidebar_blend(ui.visuals().panel_fill, egui::Color32::BLACK, 0.5),
    );
    ui.painter()
        .vline(rect.right() - 0.5, rect.y_range(), divider);
    ui.painter().hline(rect.x_range(), header.bottom(), divider);
}

/// Edit a channel name in its header. Returns commit/cancel, or None while typing.
pub(crate) fn inline_strip_name(
    ui: &mut egui::Ui,
    rect: Rect,
    name: &mut String,
    focus: &mut bool,
    color: Color32,
) -> Option<bool> {
    ui.painter().rect_filled(rect, 0.0, color);
    let id = ui.id().with("inline-strip-name");
    let starting = *focus;
    // TextEdit can consume Enter/Escape while surrendering focus. Remember the
    // intent first so Escape can never turn into a click-away commit.
    let (escape, enter) = ui.input(|input| {
        (
            input.key_pressed(egui::Key::Escape),
            input.key_pressed(egui::Key::Enter),
        )
    });
    let response = ui.put(
        rect.shrink2(Vec2::new(3.0, 3.0)),
        egui::TextEdit::singleline(name)
            .id(id)
            .char_limit(80)
            .font(FontId::proportional(12.0))
            .desired_width(f32::INFINITY),
    );
    if starting {
        response.request_focus();
        if let Some(mut state) = egui::text_edit::TextEditState::load(ui.ctx(), id) {
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(name.chars().count()),
                )));
            state.store(ui.ctx(), id);
        }
        *focus = false;
    }
    let valid = crate::workspace::valid_name(name);
    if escape || enter {
        ui.input_mut(|input| {
            input.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
            input.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
        });
    }
    let done = if escape {
        Some(false)
    } else if enter {
        if valid {
            Some(true)
        } else {
            response.request_focus();
            None
        }
    } else if !starting && response.lost_focus() {
        Some(valid)
    } else {
        None
    };
    if done.is_some() {
        response.surrender_focus();
    }
    done
}

pub fn strip_title(ui: &egui::Ui, rect: Rect, text: String, color: egui::Color32) {
    let galley = egui::WidgetText::from(egui::RichText::new(text).size(13.0).strong().color(color))
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            rect.width(),
            egui::FontId::proportional(13.0),
        );
    let origin = egui::pos2(rect.left(), rect.center().y - galley.size().y * 0.5);
    let painter = ui.painter_at(rect);
    // The bundled proportional face is light; a subtle second pass adds portable header weight.
    painter.galley(origin, galley.clone(), color);
    painter.galley(origin + egui::vec2(0.35, 0.0), galley, color);
}

pub fn sidebar_style(ui: &mut egui::Ui, theme: &AppTheme) {
    ui.spacing_mut().item_spacing = Vec2::new(5.0, 3.0);
    ui.spacing_mut().slider_width = 90.0;
    ui.style_mut()
        .text_styles
        .insert(egui::TextStyle::Body, FontId::proportional(12.0));
    ui.style_mut()
        .text_styles
        .insert(egui::TextStyle::Button, FontId::proportional(12.0));
    ui.spacing_mut().button_padding = Vec2::new(6.0, 3.0);
    ui.spacing_mut().interact_size.y = 22.0;
    ui.spacing_mut().indent = 16.0;
    // Inspector chrome shares the navigation surface in every app theme.
    // Derive its secondary surfaces from that same base instead of panel/card.
    let base = theme.navigation;
    let section = sidebar_blend(base, theme.foreground, 0.045);
    let field = if theme.dark_mode {
        sidebar_blend(base, Color32::BLACK, 0.24)
    } else {
        sidebar_blend(base, theme.foreground, 0.07)
    };
    let visuals = ui.visuals_mut();
    visuals.panel_fill = base;
    visuals.widgets.noninteractive.bg_fill = section;
    visuals.widgets.noninteractive.weak_bg_fill = section;
    visuals.collapsing_header_frame = false;
    visuals.extreme_bg_color = field;
    visuals.widgets.inactive.bg_fill = field;
    visuals.widgets.inactive.weak_bg_fill = field;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, theme.foreground.gamma_multiply(0.10));
    visuals.widgets.noninteractive.bg_stroke =
        Stroke::new(1.0, theme.foreground.gamma_multiply(0.18));
    for widget in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(3);
    }
}

/// Shared skin for every inspector; applies locally to its child UI.
pub fn inspector_style(ui: &mut egui::Ui, theme: &AppTheme) {
    inspector_controls_style(ui, theme);
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, theme.navigation);
}

/// Inspector typography, fields, rules and scrollbars without painting a surface.
/// Dialogs can reuse this skin while keeping their own frame and rounded edges.
pub fn inspector_controls_style(ui: &mut egui::Ui, theme: &AppTheme) {
    sidebar_style(ui, theme);
    ui.spacing_mut().item_spacing = Vec2::new(7.0, 6.0);
    ui.spacing_mut().button_padding = Vec2::new(6.0, 3.0);
    ui.spacing_mut().scroll.bar_width = 9.0;
    ui.style_mut().override_font_id = Some(FontId::proportional(12.0));
    let widgets = &mut ui.visuals_mut().widgets;
    for widget in [
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(1);
        widget.expansion = 0.0;
    }
}

/// Preferences share the inspector's typography, with a consistent label and
/// field column across every page of the wider settings dialog.
pub(crate) fn preference_row(ui: &mut egui::Ui, label: &str, control: impl FnOnce(&mut egui::Ui)) {
    let width = ui.available_width();
    if width < 300.0 {
        ui.label(label);
        control(ui);
        return;
    }
    let height = 24.0;
    ui.horizontal_top(|ui| {
        let (label_rect, _) =
            ui.allocate_exact_size(Vec2::new(width * 0.43, height), Sense::hover());
        ui.new_child(
            egui::UiBuilder::new()
                .max_rect(label_rect)
                .layout(Layout::left_to_right(Align::Center)),
        )
        .add(egui::Label::new(label).truncate())
        .help_fallback(|| format!("{label}\n{}", crate::help::control_description(label)));
        let (field_rect, _) = ui.allocate_exact_size(
            Vec2::new(
                (width * 0.57 - ui.spacing().item_spacing.x).max(0.0),
                height,
            ),
            Sense::hover(),
        );
        let mut field = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(label)
                .max_rect(field_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        field.set_width(field_rect.width());
        control(&mut field);
    })
    .response
    .help_fallback(|| format!("{label}\n{}", crate::help::control_description(label)));
}

pub(crate) fn preference_section(ui: &mut egui::Ui, label: &str) {
    if ui.cursor().min.y > ui.min_rect().top() + 8.0 {
        ui.add_space(10.0);
    }
    ui.add(egui::Label::new(RichText::new(label).strong()).truncate());
    ui.separator();
    ui.add_space(3.0);
}

/// Untabbed properties below the pinned identity header. Context is restored so
/// flat rows and edge-to-edge rules cannot leak into the mixer or plugin windows.
pub fn inspector_scroll(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    body: impl FnOnce(&mut egui::Ui),
) {
    let bounds_id = egui::Id::new("inspector-bounds");
    let flat_id = egui::Id::new(crate::modules::FLAT_INSPECTOR);
    let bounds = ui.available_rect_before_wrap();
    let previous = ui.data_mut(|d| {
        let previous = (d.get_temp::<Rect>(bounds_id), d.get_temp::<bool>(flat_id));
        d.insert_temp(bounds_id, bounds);
        d.insert_temp(flat_id, true);
        previous
    });
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(10, 5))
                .show(ui, body);
        });
    ui.data_mut(|d| {
        d.remove::<Rect>(bounds_id);
        d.remove::<bool>(flat_id);
        if let Some(value) = previous.0 {
            d.insert_temp(bounds_id, value);
        }
        if let Some(value) = previous.1 {
            d.insert_temp(flat_id, value);
        }
    });
}

pub fn sidebar_header(
    ui: &mut egui::Ui,
    icon: Icon,
    title: &str,
    subtitle: &str,
    metadata: &str,
    description: &str,
) -> egui::Response {
    egui::Frame::new()
        .inner_margin(8)
        .show(ui, |ui| {
            let close = ui
                .horizontal_top(|ui| {
                    let (badge, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                    ui.painter().rect_filled(
                        badge,
                        5.0,
                        ui.visuals().widgets.noninteractive.bg_fill,
                    );
                    icons::paint(ui, badge, icon, ui.visuals().text_color());
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        ui.visuals_mut().button_frame = false;
                        let close = icons::sized_button(ui, Icon::Close, false, 24.0, description);
                        close.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, description)
                        });
                        ui.with_layout(Layout::top_down(Align::Min), |ui| {
                            ui.add(
                                egui::Label::new(RichText::new(title).size(13.0).strong())
                                    .truncate(),
                            );
                            ui.add(
                                egui::Label::new(RichText::new(subtitle).size(11.0).weak())
                                    .truncate(),
                            );
                        });
                        close
                    })
                    .inner
                })
                .inner;
            ui.add_space(2.0);
            ui.label(RichText::new(metadata).size(11.0).weak());
            close
        })
        .inner
}

pub fn sidebar_rule(ui: &mut egui::Ui, bounds: Rect) {
    let (row, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    let mut clip = ui.clip_rect();
    clip.min.x = bounds.left();
    clip.max.x = bounds.right();
    ui.painter().with_clip_rect(clip).hline(
        bounds.x_range(),
        row.center().y,
        Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
    );
}

fn navigation_color(theme: &AppTheme) -> Color32 {
    theme.navigation
}

pub fn navigation_surface(ui: &egui::Ui, rect: Rect, theme: &AppTheme) {
    let color = navigation_color(theme);
    ui.painter().rect_filled(rect, 0.0, color);
    ui.painter().hline(
        rect.x_range(),
        rect.bottom(),
        Stroke::new(1.0, theme.foreground.gamma_multiply(0.14)),
    );
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum BrowserTab {
    #[default]
    Visualizers,
    Media,
    Layers,
    Colors,
}

pub struct ToolRailResponse {
    pub visualizers: egui::Response,
    pub media: egui::Response,
    pub layers: egui::Response,
    pub colors: egui::Response,
}

/// Persistent tools share a single resizable drawer.
pub fn tool_rail(
    ui: &mut egui::Ui,
    rect: Rect,
    browser_open: bool,
    tab: BrowserTab,
    theme: &AppTheme,
) -> ToolRailResponse {
    ui.painter().rect_filled(rect, 0.0, navigation_color(theme));
    ui.painter().vline(
        rect.right(),
        rect.y_range(),
        Stroke::new(1.0, theme.foreground.gamma_multiply(0.14)),
    );
    let mut tool = |index, icon, selected, description, label| {
        let control = Rect::from_min_size(
            rect.min
                + Vec2::new(
                    (TOOL_RAIL_WIDTH - TOOL_SIZE) * 0.5,
                    NAV_PADDING + index as f32 * (TOOL_SIZE + 8.0),
                ),
            Vec2::splat(TOOL_SIZE),
        );
        if selected {
            ui.painter()
                .rect_filled(control, 5.0, theme.foreground.gamma_multiply(0.07));
        }
        let mut tools = navigation_region(ui, control, label, theme);
        tools.set_clip_rect(rect.intersect(ui.clip_rect()));
        let response = icons::toolbar_toggle(&mut tools, icon, selected, TOOL_SIZE, description);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
        response
    };
    ToolRailResponse {
        visualizers: tool(
            0,
            Icon::Plus,
            browser_open && tab == BrowserTab::Visualizers,
            "Add a visualizer · Cmd/Ctrl+Shift+A",
            "Add a visualizer",
        ),
        media: tool(
            1,
            Icon::Media,
            browser_open && tab == BrowserTab::Media,
            "Project media · Import images, videos and audio",
            "Project media",
        ),
        colors: tool(
            3,
            Icon::Palette,
            browser_open && tab == BrowserTab::Colors,
            "Colors · Edit and save gradients",
            "Colors",
        ),
        layers: tool(
            2,
            Icon::Strata,
            browser_open && tab == BrowserTab::Layers,
            "Layers · Compose panes for output and recording",
            "Layers",
        ),
    }
}

/// Shared drawer chrome and body clipping for the Visualizers and Media tools.
pub fn browser_frame(
    ui: &mut egui::Ui,
    rect: Rect,
    theme: &AppTheme,
    title: &str,
) -> (egui::Ui, bool) {
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(title).max_rect(rect));
    inspector_style(&mut child, theme);
    let mut clip = rect.intersect(ui.clip_rect());
    clip.max.x -= 4.0;
    child.set_clip_rect(clip);
    ui.painter().vline(
        rect.right(),
        rect.y_range(),
        child.visuals().widgets.noninteractive.bg_stroke,
    );
    let close = egui::Frame::new()
        .inner_margin(8)
        .show(&mut child, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(title).size(13.0).strong());
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    ui.visuals_mut().button_frame = false;
                    icons::sized_button(ui, Icon::Close, false, 24.0, "Close the browser")
                })
                .inner
            })
            .inner
        })
        .inner;
    sidebar_rule(&mut child, rect);
    (child, close.clicked())
}

pub fn navigation_region(ui: &mut egui::Ui, rect: Rect, id: &str, theme: &AppTheme) -> egui::Ui {
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(rect));
    let field = if theme.dark_mode {
        Color32::from_rgb(
            theme.background.r().saturating_sub(4),
            theme.background.g().saturating_sub(4),
            theme.background.b().saturating_sub(4),
        )
    } else {
        theme.background
    };
    child.spacing_mut().interact_size.y = NAV_CONTROL_HEIGHT;
    child.spacing_mut().button_padding = Vec2::new(6.0, 3.0);
    child.spacing_mut().item_spacing.x = 6.0;
    child.style_mut().override_font_id = Some(FontId::proportional(13.0));
    let visuals = child.visuals_mut();
    visuals.widgets.inactive.bg_fill = field;
    visuals.widgets.inactive.weak_bg_fill = field;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, theme.muted.gamma_multiply(0.65));
    visuals.widgets.inactive.fg_stroke.color = theme.foreground;
    visuals.widgets.hovered.bg_fill = theme.selection;
    visuals.widgets.hovered.weak_bg_fill = theme.selection;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, theme.accent);
    visuals.widgets.hovered.fg_stroke.color = theme.foreground;
    visuals.widgets.active.bg_fill = theme.selection;
    visuals.widgets.active.weak_bg_fill = theme.selection;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, theme.accent);
    visuals.widgets.active.fg_stroke.color = theme.foreground;
    visuals.selection.bg_fill = theme.selection;
    visuals.selection.stroke = Stroke::new(1.0, theme.foreground);
    child
}

#[derive(Clone, Debug)]
pub enum MediaPayload {
    Embedded(crate::modules::ImageAsset),
    Disk(crate::media::files::AssetRef),
}
#[derive(Clone, Debug)]
pub enum DragPayload {
    Component(ModuleKind),
    Media(MediaPayload),
    Pane(usize),
    Mixer(Option<usize>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    View,
    Layout,
    Component,
}
impl Scope {
    fn label(self) -> &'static str {
        match self {
            Self::View => "Full views",
            Self::Layout => "Layouts",
            Self::Component => "Instrument presets",
        }
    }
    fn matches(self, content: &PresetContent) -> bool {
        matches!(
            (self, content),
            (Self::View, PresetContent::View { .. })
                | (Self::Layout, PresetContent::Layout(_))
                | (Self::Component, PresetContent::Component(_))
        )
    }
}
pub enum Action {
    Apply(String),
    Favorite(String),
    Add(ModuleKind),
    Save(String, Scope, String),
    Rename(String, String, String),
    Delete(String),
}
struct SaveDialog {
    name: String,
    scope: Scope,
    note: String,
    focus: bool,
}
#[derive(Default)]
pub struct Manager {
    pub(crate) instrument_id: Option<String>,
    pub(crate) external_id: Option<String>,
    presets_open: bool,
    pub library_open: bool,
    pub browser_tab: BrowserTab,
    preset_search: String,
    favorites_only: bool,
    scope: Option<Scope>,
    save: Option<SaveDialog>,
    rename: Option<(String, String, String)>,
    last_suggested_name: Option<String>,
    delete: Option<String>,
}
impl Manager {
    pub(crate) fn begin_save(&mut self, storage: &Storage, scope: Scope) {
        let name = crate::scenes::suggest_preset_name(
            storage.presets.iter().map(|p| p.name.as_str()),
            self.last_suggested_name.as_deref(),
        );
        self.last_suggested_name = Some(name.clone());
        self.save = Some(SaveDialog {
            name,
            scope,
            focus: true,
            note: storage
                .presets
                .iter()
                .find(|p| {
                    !p.factory()
                        && scope.matches(&p.content)
                        && p.id
                            == if scope == Scope::Component {
                                self.instrument_id.as_deref().unwrap_or("")
                            } else {
                                &storage.active
                            }
                })
                .map_or_else(String::new, |p| p.note.clone()),
        });
    }
    pub fn finish_save(&mut self) {
        self.save = None;
        self.presets_open = false;
    }
    pub fn toggle_browser(&mut self, tab: BrowserTab) {
        self.library_open = !self.library_open || self.browser_tab != tab;
        self.browser_tab = tab;
    }
    pub fn open_presets(&mut self, scope: Scope) {
        self.favorites_only = false;
        self.preset_search.clear();
        self.presets_open = true;
        self.scope = Some(scope);
    }

    pub fn modal_open(&self) -> bool {
        self.presets_open || self.save.is_some() || self.rename.is_some() || self.delete.is_some()
    }
    fn preset_catalog(
        &mut self,
        ui: &mut egui::Ui,
        storage: &Storage,
        selected_kind: ModuleKind,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        let current_scope = self.scope.unwrap_or(Scope::View);
        let mut scope = current_scope;
        ui.horizontal(|ui| {
            if scope == Scope::Component {
                ui.strong(selected_kind.label());
            } else {
                for tab in [Scope::Layout, Scope::View] {
                    ui.selectable_value(&mut scope, tab, tab.label());
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button(match scope {
                        Scope::Layout => "Save layout…",
                        Scope::View => "Save full view…",
                        Scope::Component => "Save preset…",
                    })
                    .clicked()
                {
                    self.begin_save(storage, scope);
                }
            });
        });
        if scope != current_scope {
            self.favorites_only = false;
            self.preset_search.clear();
        }
        self.scope = Some(scope);
        ui.horizontal(|ui| {
            ui.add_sized(
                [(ui.available_width() - 88.).max(80.), 24.],
                egui::TextEdit::singleline(&mut self.preset_search)
                    .hint_text("Search names and notes…"),
            );
            ui.toggle_value(&mut self.favorites_only, "Favorites");
        });
        ui.separator();
        let query = self.preset_search.trim().to_lowercase();
        let mut candidates = if scope == Scope::Component {
            storage.instrument_presets(selected_kind, self.external_id.as_deref())
        } else {
            let mut list: Vec<_> = storage
                .presets
                .iter()
                .filter(|p| scope.matches(&p.content))
                .collect();
            list.sort_by_key(|p| p.factory());
            list
        };
        if self.favorites_only {
            candidates.retain(|p| storage.favorites.contains(&p.id));
        }
        candidates.retain(|p| {
            query.is_empty()
                || p.name.to_lowercase().contains(&query)
                || p.note.to_lowercase().contains(&query)
        });
        let active = if scope == Scope::Component {
            self.instrument_id.as_deref().unwrap_or("")
        } else {
            &storage.active
        };
        ui.horizontal(|ui| {
            ui.weak(format!("{} presets", candidates.len()));
            if ui.available_width() > 330. {
                ui.weak("·  Right-click for favorites and options");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(!candidates.is_empty(), egui::Button::new("›"))
                    .help_text("Next preset in this category")
                    .clicked()
                {
                    actions.push(Action::Apply(cycle(&candidates, active, 1)));
                }
                if ui
                    .add_enabled(!candidates.is_empty(), egui::Button::new("‹"))
                    .help_text("Previous preset in this category")
                    .clicked()
                {
                    actions.push(Action::Apply(cycle(&candidates, active, -1)));
                }
            });
        });
        egui::ScrollArea::vertical()
            .id_salt("visual-preset-catalog")
            .auto_shrink([false, false])
            .max_height((ui.ctx().content_rect().height() - 198.0).clamp(120.0, 560.0))
            .show(ui, |ui| {
                if candidates.is_empty() {
                    ui.weak(if self.favorites_only {
                        "Right-click a preset and choose Add to favorites."
                    } else {
                        "No matching presets."
                    });
                }
                for is_factory in [false, true] {
                    let items: Vec<_> = candidates
                        .iter()
                        .copied()
                        .filter(|p| p.factory() == is_factory)
                        .collect();
                    if items.is_empty() {
                        continue;
                    }
                    ui.label(if is_factory { "Factory" } else { "Saved" });
                    let columns = ((ui.available_width() + 6.0) / 155.0).floor().max(1.0) as usize;
                    let width =
                        (ui.available_width() - 6.0 * (columns - 1) as f32) / columns as f32;
                    for row in items.chunks(columns) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for preset in row {
                                let selected = active == preset.id;
                                let favorite = storage.favorites.contains(&preset.id);
                                let response = preset_card(ui, preset, width, selected, favorite);
                                if response.clicked() {
                                    actions.push(Action::Apply(preset.id.clone()));
                                    self.presets_open = false;
                                }
                                crate::dropdown::context_popup(
                                    ui,
                                    egui::Popup::context_menu(&response),
                                )
                                .show(|ui| {
                                    if ui
                                        .button(if favorite {
                                            "Remove from favorites"
                                        } else {
                                            "Add to favorites"
                                        })
                                        .clicked()
                                    {
                                        actions.push(Action::Favorite(preset.id.clone()));
                                        ui.close();
                                    }
                                    if !preset.factory() && ui.button("Manage preset…").clicked()
                                    {
                                        self.rename = Some((
                                            preset.id.clone(),
                                            preset.name.clone(),
                                            preset.note.clone(),
                                        ));
                                        ui.close();
                                    }
                                });
                            }
                        });
                    }
                }
            });
        actions
    }
    pub fn library(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        theme: &AppTheme,
        can_add: bool,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        let (mut child, close) = browser_frame(ui, rect, theme, "Visualizers");
        if close {
            self.library_open = false;
        }
        egui::ScrollArea::vertical().id_salt("component-results").auto_shrink([false, false]).show(&mut child, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (index, (category, kinds)) in component_groups().iter().filter(|(_,kinds)| kinds.iter().copied().any(crate::visualizer_catalog::season::available)).enumerate() {
                let category = category.as_str();
                if index > 0 {
                    sidebar_rule(ui, rect);
                }
                ui.scope(|ui| {
                    ui.spacing_mut().button_padding = Vec2::new(10.0, 12.0);
                    ui.spacing_mut().indent = 26.0;
                    ui.visuals_mut().collapsing_header_frame = true;
                    let widgets = &mut ui.visuals_mut().widgets;
                    for widget in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active, &mut widgets.open] {
                        widget.bg_stroke = Stroke::NONE;
                        widget.weak_bg_fill = Color32::TRANSPARENT;
                    }
                    egui::CollapsingHeader::new(RichText::new(category).strong())
                        .id_salt(("visualizer-category", category))
                        .default_open(true)
                        .show_unindented(ui, |ui| {
                            for kind in kinds.iter().copied().filter(|k| crate::visualizer_catalog::season::available(*k)) {
                                ui.push_id(crate::visualizer_catalog::builtin().descriptor(kind).id.as_str(), |ui| {
                                    let (row, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click_and_drag());
                                    let response = drag_cursor(response);
                                    if response.hovered() || response.dragged() { ui.painter().rect_filled(row, 0.0, ui.visuals().widgets.noninteractive.bg_fill); }
                                    let badge = Rect::from_center_size(egui::pos2(row.left() + 20.0, row.center().y), Vec2::splat(20.0));
                                    icons::paint(ui, badge, kind.icon(), theme.foreground);
                                    let labels = Rect::from_min_max(egui::pos2(badge.right() + 9.0, row.top()),
                                        egui::pos2(row.right() - 32.0, row.bottom()));
                                    // Paint labels without child widgets so the whole row keeps
                                    // its click/drag interaction, including directly over text.
                                    let mut job = egui::text::LayoutJob::simple(kind.label().into(), FontId::proportional(12.0), theme.foreground, labels.width());
                                    job.wrap.max_rows = 1;
                                    let galley = ui.painter().layout_job(job);
                                    let position = egui::pos2(labels.left(), labels.center().y - galley.size().y * 0.5);
                                    ui.painter_at(labels).galley(position, galley, theme.foreground);
                                    paint_drag_grip(ui, Rect::from_center_size(egui::pos2(row.right() - 18.0, row.center().y), Vec2::splat(16.0)), theme.muted);
                                    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Add {}", kind.label())));
                                    response.dnd_set_drag_payload(DragPayload::Component(kind));
                                    if response.clicked() && can_add { actions.push(Action::Add(kind)); }
                                    response.help_text(format!("{} Drag to a pane edge to add, or its center to replace. Click to add beside the selected pane.", kind.description()));
                                });
                            }
                        });
                });
            }
            sidebar_rule(ui, rect);
            egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 12)).show(ui, |ui| {
                ui.label(RichText::new(if can_add { "Drag to a pane edge to split, or its center to replace." }
                    else { "16 panes are open. Close one to add, or drag to replace." }).size(11.0).weak());
            });
        });
        actions
    }
    pub fn dialogs(
        &mut self,
        ctx: &egui::Context,
        storage: &Storage,
        selected_kind: ModuleKind,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        if self.presets_open {
            let width = (ctx.content_rect().width() - 72.0).clamp(360.0, 760.0);
            let response = egui::Modal::new(egui::Id::new("visual-preset-catalog-dialog"))
                .area(
                    egui::Modal::default_area(egui::Id::new("visual-preset-catalog-dialog"))
                        .default_height((ctx.content_rect().height() - 48.).clamp(310., 714.))
                        .fade_in(false),
                )
                .frame(
                    egui::Frame::popup(&ctx.style_of(ctx.theme()))
                        .corner_radius(3.0)
                        .inner_margin(10.0),
                )
                .show(ctx, |ui| {
                    ui.set_width(width);
                    let base = ui.visuals().window_fill;
                    let text = ui.visuals().text_color();
                    let accent = ui.visuals().selection.bg_fill;
                    let selected_ink = ui.visuals().selection.stroke;
                    crate::dropdown::popup_style(ui.style_mut(), base, text, accent);
                    ui.visuals_mut().override_text_color = None;
                    ui.visuals_mut().selection.bg_fill = accent;
                    ui.visuals_mut().selection.stroke = selected_ink;
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    ui.style_mut().override_font_id = Some(FontId::proportional(12.0));
                    ui.horizontal(|ui| {
                        ui.strong(if self.scope == Some(Scope::Component) {
                            "Instrument presets"
                        } else {
                            "Layouts & full views"
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icons::sized_button(ui, Icon::Close, false, 24.0, "Close browser")
                                .clicked()
                            {
                                self.presets_open = false;
                            }
                        });
                    });
                    ui.separator();
                    actions.extend(self.preset_catalog(ui, storage, selected_kind));
                });
            if response.should_close() {
                self.presets_open = false;
            }
        }

        let mut finish = false;
        if let Some(save) = &mut self.save {
            let response =
                egui::Modal::new(egui::Id::new("save-workspace-preset")).show(ctx, |ui| {
                    ui.set_width(360.0);
                    ui.heading(match save.scope {
                        Scope::Component => format!("Save {} preset", selected_kind.label()),
                        Scope::Layout => "Save layout".into(),
                        Scope::View => "Save full view".into(),
                    });
                    ui.small("Creates a new preset. Earlier saves stay in the library.");
                    ui.label("Name");
                    let name_field = ui.add(
                        egui::TextEdit::singleline(&mut save.name)
                            .hint_text("Preset name")
                            .desired_width(f32::INFINITY),
                    );
                    if save.focus {
                        name_field.request_focus();
                        save.focus = false;
                    }
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let editing_note = crate::scenes::note_field(ui, &mut save.note).has_focus();
                    ui.weak(match save.scope {
                        Scope::Component => "Only this instrument’s settings",
                        Scope::Layout => "Pane placement and sizes only",
                        Scope::View => "Pane layout, instruments, background and macros",
                    });
                    let name = save.name.trim();
                    let duplicate = storage.presets.iter().any(|p| {
                        p.name.eq_ignore_ascii_case(name) && save.scope.matches(&p.content)
                    });
                    if duplicate {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            "This name is already used in that category.",
                        );
                    }
                    let valid = workspace::valid_name(name)
                        && crate::scenes::valid_note(&save.note)
                        && !duplicate
                        && storage.presets.iter().filter(|p| !p.factory()).count() < 256;
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(valid, egui::Button::new("Save preset"))
                            .clicked()
                            || (enter && !editing_note && valid)
                        {
                            actions.push(Action::Save(
                                name.into(),
                                save.scope,
                                save.note.trim().into(),
                            ));
                        }
                        if ui.button("Cancel").clicked() {
                            finish = true;
                        }
                    });
                    if let Some(error) = &storage.notice {
                        ui.small(error);
                    }
                });
            if response.should_close() {
                finish = true;
            }
        }
        if finish {
            self.save = None;
        }
        finish = false;
        if let Some((id, name, note)) = &mut self.rename {
            let response =
                egui::Modal::new(egui::Id::new("manage-workspace-preset")).show(ctx, |ui| {
                    ui.set_width(320.0);
                    ui.heading("Manage preset");
                    ui.add(egui::TextEdit::singleline(name).desired_width(f32::INFINITY));
                    crate::scenes::note_field(ui, note);
                    let same_scope = storage
                        .presets
                        .iter()
                        .find(|p| p.id == *id)
                        .map(|p| p.content.label());
                    let duplicate = storage.presets.iter().any(|p| {
                        p.id != *id
                            && p.name.eq_ignore_ascii_case(name.trim())
                            && Some(p.content.label()) == same_scope
                    });
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                workspace::valid_name(name.trim())
                                    && !duplicate
                                    && crate::scenes::valid_note(note),
                                egui::Button::new("Save changes"),
                            )
                            .clicked()
                        {
                            actions.push(Action::Rename(
                                id.clone(),
                                name.trim().into(),
                                note.trim().into(),
                            ));
                            finish = true;
                        }
                        if ui.button("Delete…").clicked() {
                            self.delete = Some(id.clone());
                            finish = true;
                        }
                        if ui.button("Cancel").clicked() {
                            finish = true;
                        }
                    });
                });
            if response.should_close() {
                finish = true;
            }
        }
        if finish {
            self.rename = None;
        }
        finish = false;
        if let Some(id) = &self.delete {
            let response =
                egui::Modal::new(egui::Id::new("delete-workspace-preset")).show(ctx, |ui| {
                    ui.heading("Delete preset?");
                    ui.label("The current workspace will stay as it is.");
                    ui.horizontal(|ui| {
                        if ui.button("Delete preset").clicked() {
                            actions.push(Action::Delete(id.clone()));
                            finish = true;
                        }
                        if ui.button("Cancel").clicked() {
                            finish = true;
                        }
                    });
                });
            if response.should_close() {
                finish = true;
            }
        }
        if finish {
            self.delete = None;
        }
        actions
    }
}
fn preset_card(
    ui: &mut egui::Ui,
    preset: &Preset,
    width: f32,
    selected: bool,
    favorite: bool,
) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 104.0), Sense::hover());
    let response = ui.interact(
        rect,
        ui.id().with(("preset-card", &preset.id)),
        Sense::click(),
    );
    #[cfg(test)]
    ui.data_mut(|d| d.insert_temp(egui::Id::new(("visual-preset-rect", &preset.id)), rect));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let visuals = ui.visuals();
    let fill = if response.hovered() || selected {
        visuals.widgets.hovered.bg_fill
    } else {
        visuals.widgets.inactive.bg_fill
    };
    let border = if selected {
        visuals.selection.bg_fill
    } else {
        visuals.widgets.inactive.bg_stroke.color
    };
    ui.painter().rect_filled(rect, 3.0, fill);
    ui.painter().rect_stroke(
        rect,
        3.0,
        Stroke::new(if selected { 1.5 } else { 1.0 }, border),
        egui::StrokeKind::Inside,
    );
    let preview = Rect::from_min_max(
        rect.min + Vec2::splat(6.0),
        egui::pos2(rect.right() - 6.0, rect.top() + 58.0),
    );
    ui.painter()
        .rect_filled(preview, 2.0, visuals.extreme_bg_color);
    if let Some(tree) = preset.content.tree() {
        thumbnail(
            ui,
            tree,
            &preset.content,
            preview.shrink(3.0),
            visuals.selection.bg_fill,
        );
    } else if let Some(index) = preset
        .id
        .strip_prefix("factory:pack:")
        .and_then(|i| i.parse().ok())
    {
        let image = crate::scenes::packs::thumbnail(ui, index);
        ui.painter().image(
            image.id(),
            preview,
            Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1., 1.)),
            Color32::WHITE,
        );
    } else if let PresetContent::Component(settings) = &preset.content {
        use crate::colors::Palette;
        let palette = match preset.id.rsplit(':').next() {
            Some("studio") if preset.factory() => Some(settings.studio_palette()),
            Some("aurora") if preset.factory() => Some(Palette::Aurora),
            Some("ember") if preset.factory() => Some(Palette::Ember),
            _ => None,
        };
        let mut color = visuals.selection.bg_fill;
        if let Some(palette) = palette {
            let gradient = palette.gradient(&AppTheme::default());
            color = gradient.color(0.72);
            let strip = Rect::from_min_max(
                egui::pos2(preview.left(), preview.bottom() - 5.),
                preview.max,
            );
            for i in 0..64 {
                let x = strip.left() + strip.width() * i as f32 / 64.;
                ui.painter().rect_filled(
                    Rect::from_min_size(
                        egui::pos2(x, strip.top()),
                        Vec2::new(strip.width() / 64. + 0.5, strip.height()),
                    ),
                    0.,
                    gradient.color(i as f32 / 63.),
                );
            }
        }
        icons::paint(
            ui,
            Rect::from_center_size(preview.center() - Vec2::new(0., 2.), Vec2::splat(38.0)),
            settings.kind().icon(),
            color,
        );
    }
    if favorite {
        let center = preview.right_top() + egui::vec2(-11., 11.);
        ui.painter()
            .circle_filled(center, 9., Color32::from_black_alpha(188));
        let points: Vec<_> = (0..10)
            .map(|i| {
                let angle = i as f32 * std::f32::consts::PI / 5. - std::f32::consts::FRAC_PI_2;
                center + Vec2::angled(angle) * if i % 2 == 0 { 6.5 } else { 3. }
            })
            .collect();
        ui.painter().add(egui::Shape::closed_line(
            points,
            Stroke::new(1.4, visuals.selection.bg_fill),
        ));
    }
    let name_rect = Rect::from_min_max(
        egui::pos2(rect.left() + 6.0, preview.bottom() + 4.0),
        egui::pos2(rect.right() - 6.0, preview.bottom() + 22.0),
    );
    let detail_rect = name_rect.translate(Vec2::new(0.0, 19.0));
    let detail = match &preset.content {
        PresetContent::Component(_) if !preset.note.is_empty() => {
            preset.note.lines().next().unwrap_or_default()
        }
        PresetContent::Component(settings) => settings.kind().label(),
        PresetContent::View { .. } => "Full view",
        PresetContent::Layout(_) => "Layout",
    };
    for (label, area, color, size) in [
        (&*preset.name, name_rect, visuals.text_color(), 12.0),
        (detail, detail_rect, visuals.weak_text_color(), 10.0),
    ] {
        let galley = egui::WidgetText::from(label).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            area.width(),
            FontId::proportional(size),
        );
        ui.painter_at(area).galley(
            egui::pos2(area.left(), area.center().y - galley.size().y * 0.5),
            galley,
            color,
        );
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, &preset.name)
    });
    response.help_text(format!(
        "{}\n{}\nClick to apply · Right-click for options.",
        preset.name, preset.note
    ))
}
pub(crate) fn cycle(presets: &[&Preset], active: &str, delta: isize) -> String {
    let Some(current) = presets.iter().position(|p| p.id == active) else {
        return presets[if delta > 0 { 0 } else { presets.len() - 1 }]
            .id
            .clone();
    };
    let next = (current as isize + delta).rem_euclid(presets.len() as isize) as usize;
    presets[next].id.clone()
}
fn thumbnail(
    ui: &egui::Ui,
    tree: &workspace::Tile,
    content: &PresetContent,
    rect: Rect,
    color: Color32,
) {
    for (index, cell) in tree.geometry_with_gaps(rect, false).0 {
        let cell = cell.shrink(1.0);
        if cell.width() < 2.0 || cell.height() < 2.0 {
            continue;
        }
        ui.painter()
            .rect_filled(cell, 1.0, color.gamma_multiply(0.15));
        ui.painter().rect_stroke(
            cell,
            1.0,
            Stroke::new(0.7, color.gamma_multiply(0.7)),
            egui::StrokeKind::Inside,
        );
        if let PresetContent::View { panes, .. } = content
            && let Some(pane) = panes.get(index)
        {
            let size = cell.width().min(cell.height()).min(22.0) - 2.0;
            if size >= 8.0 {
                icons::paint(
                    ui,
                    Rect::from_center_size(cell.center(), Vec2::splat(size)),
                    pane.kind.icon(),
                    color,
                );
            }
        }
    }
}

/// Use an open hand for a movable item, then a closed hand for the full drag,
/// including when the pointer leaves the original handle.
pub fn drag_cursor(response: egui::Response) -> egui::Response {
    let cursor = if response.dragged() {
        egui::CursorIcon::Grabbing
    } else {
        egui::CursorIcon::Grab
    };
    response.on_hover_and_drag_cursor(cursor)
}

pub fn drag_grip(ui: &mut egui::Ui, id: usize) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(24.0, 24.0), Sense::drag());
    let color = ui.visuals().weak_text_color();
    paint_drag_grip(ui, rect, color);
    response.dnd_set_drag_payload(DragPayload::Pane(id));
    drag_cursor(response).help_text(
        "Drag this pane to an edge to move it, or onto another pane's center to swap positions.",
    )
}

fn paint_drag_grip(ui: &egui::Ui, rect: Rect, color: Color32) {
    for x in [-2.5, 2.5] {
        for y in [-5.0, 0.0, 5.0] {
            ui.painter()
                .circle_filled(rect.center() + Vec2::new(x, y), 1.1, color);
        }
    }
}
pub fn drop_hint(ui: &egui::Ui, rect: Rect, message: &str, accent: Color32) {
    let painter = ui.painter_at(ui.clip_rect());
    painter.rect_filled(rect, 6.0, accent.gamma_multiply(0.22));
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(2.0, accent),
        egui::StrokeKind::Inside,
    );
    let label = painter.layout_no_wrap(message.into(), FontId::proportional(12.0), Color32::WHITE);
    let size = label.size() + Vec2::new(16.0, 10.0);
    let backing = Rect::from_center_size(rect.center(), size);
    painter.rect_filled(backing, 4.0, Color32::from_black_alpha(225));
    painter.galley(backing.min + Vec2::new(8.0, 5.0), label, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Pos2;
    #[test]
    fn instrument_search_only_shows_compatible_presets_and_applies_the_chosen_card() {
        let dir =
            std::env::temp_dir().join(format!("symphos-visual-catalog-{}", std::process::id()));
        let mut storage = Storage::new(dir);
        storage.presets.push(Preset {
            id: "example-component".into(),
            name: "Example waveform".into(),
            note: String::new(),
            audio_inputs: vec![],
            signals: vec![],
            content: PresetContent::Component(Box::new(
                crate::modules::ModulePane::new(ModuleKind::Waveform).copy_settings(),
            )),
        });
        let mut manager = Manager::default();
        manager.open_presets(Scope::Component);
        manager.preset_search = "Example waveform".into();
        let ctx = egui::Context::default();
        let draw = |manager: &mut Manager, kind, events| {
            let mut actions = Vec::new();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 510.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    actions = manager.preset_catalog(ui, &storage, kind);
                },
            );
            output.textures_delta.clear();
            actions
        };
        draw(&mut manager, ModuleKind::Waterfall, vec![]);
        assert!(
            ctx.data(
                |d| d.get_temp::<Rect>(egui::Id::new(("visual-preset-rect", "example-component")))
            )
            .is_none()
        );
        draw(&mut manager, ModuleKind::Waveform, vec![]);
        let rect = ctx
            .data(|d| {
                d.get_temp::<Rect>(egui::Id::new(("visual-preset-rect", "example-component")))
            })
            .unwrap();
        let pos = rect.center();
        let pointer = |pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        draw(
            &mut manager,
            ModuleKind::Waveform,
            vec![egui::Event::PointerMoved(pos), pointer(true)],
        );
        assert!(
            matches!(draw(&mut manager,ModuleKind::Waveform,vec![pointer(false)]).as_slice(),[Action::Apply(id)] if id=="example-component")
        );
    }
    #[test]
    fn visual_preset_save_generates_a_new_name_and_retains_note_until_success() {
        let dir =
            std::env::temp_dir().join(format!("symphos-visual-save-dialog-{}", std::process::id()));
        let mut storage = Storage::new(dir);
        let mut manager = Manager::default();
        manager.begin_save(&storage, Scope::View);
        let first = manager.save.as_ref().unwrap().name.clone();
        assert_eq!(first.split_whitespace().count(), 3);
        manager.finish_save();
        manager.begin_save(&storage, Scope::View);
        let save = manager.save.as_mut().unwrap();
        assert_ne!(first, save.name);
        save.note = "My song".into();
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            manager.dialogs(ui.ctx(), &storage, ModuleKind::Filament);
        });
        out.textures_delta.clear();
        let mut actions = Vec::new();
        let mut out = ctx.run_ui(
            egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Enter,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ui| {
                actions = manager.dialogs(ui.ctx(), &storage, ModuleKind::Filament);
            },
        );
        out.textures_delta.clear();
        assert!(matches!(&actions[..], [Action::Save(_, Scope::View, note)] if note == "My song"));
        assert!(
            manager.save.is_some(),
            "keep fields until the disk write succeeds"
        );
        storage.notice = Some("No space left on device".into());
        let mut out = ctx.run_ui(Default::default(), |ui| {
            manager.dialogs(ui.ctx(), &storage, ModuleKind::Filament);
        });
        out.textures_delta.clear();
        assert_eq!(manager.save.as_ref().unwrap().note, "My song");
        manager.finish_save();
        assert!(!manager.modal_open());
    }

    #[test]
    fn browser_categories_keep_the_five_analyzers_as_primitives_and_cover_all_modules() {
        let primitives = component_groups()
            .iter()
            .find(|(name, _)| name == "Primitives")
            .unwrap()
            .1
            .as_slice();
        assert_eq!(primitives.len(), 5);
        for kind in [
            ModuleKind::Spectrum,
            ModuleKind::Waveform,
            ModuleKind::Spectrogram,
            ModuleKind::Stereometer,
            ModuleKind::Oscilloscope,
        ] {
            assert!(primitives.contains(&kind));
        }
        let all: Vec<_> = component_groups()
            .iter()
            .flat_map(|(_, kinds)| kinds.iter().copied())
            .collect();
        assert_eq!(all.len(), ModuleKind::ALL.len() - 1);
        for kind in ModuleKind::ALL {
            assert_eq!(
                all.iter().filter(|k| **k == kind).count(),
                usize::from(kind != ModuleKind::Cathedral)
            );
        }
    }

    #[test]
    fn component_drawer_exposes_every_registered_visualizer() {
        let ctx = egui::Context::default();
        let mut manager = Manager::default();
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 1800.0));
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            },
            |ui| {
                manager.library(ui, rect, &AppTheme::default(), true);
            },
        );
        for kind in ModuleKind::ALL {
            assert_eq!(output.shapes.iter().filter(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == kind.label())).count(), usize::from(kind != ModuleKind::Cathedral), "{} catalog visibility", kind.label());
        }
        output.textures_delta.clear();
    }
    #[test]
    fn visualizer_categories_collapse_independently_and_remember_their_state() {
        let ctx = egui::Context::default();
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            ctx.style_mut_of(theme, |style| style.animation_time = 0.0);
        }
        let mut manager = Manager::default();
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 1800.0));
        let mut frame = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(rect),
                    events,
                    ..Default::default()
                },
                |ui| {
                    manager.library(ui, rect, &AppTheme::default(), true);
                },
            );
            output.textures_delta.clear();
            output
        };
        let text_rect = |output: &egui::FullOutput, label: &str| {
            output.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text == label => {
                    Some(Rect::from_min_size(t.pos, t.galley.size()))
                }
                _ => None,
            })
        };
        let output = frame(vec![]);
        // The entire header is clickable, including the empty space after its name.
        let pos = Pos2::new(260.0, text_rect(&output, "Primitives").unwrap().center().y);
        for open in [false, true] {
            for pressed in [true, false] {
                frame(vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::default(),
                    },
                ]);
            }
            let output = frame(vec![]);
            assert_eq!(
                text_rect(&output, ModuleKind::Spectrum.label()).is_some(),
                open
            );
            assert!(text_rect(&output, ModuleKind::Waterfall.label()).is_some());
            assert!(text_rect(&output, "Primitives").is_some());
            // Another frame reconstructs the drawer without resetting the category.
            let output = frame(vec![]);
            assert_eq!(
                text_rect(&output, ModuleKind::Oscilloscope.label()).is_some(),
                open
            );
        }
    }

    #[test]
    fn preset_navigation_wraps_within_the_filtered_category() {
        let presets = workspace::factory_presets();
        let views: Vec<_> = presets
            .iter()
            .filter(|p| Scope::View.matches(&p.content))
            .collect();
        assert_eq!(cycle(&views, &views[0].id, -1), views.last().unwrap().id);
        assert_eq!(cycle(&views, &views.last().unwrap().id, 1), views[0].id);
    }
    #[test]
    fn drop_targets_are_unambiguous_at_edges_and_center() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::splat(400.0));
        for (point, expected) in [
            (Pos2::new(5.0, 200.0), workspace::Edge::Left),
            (Pos2::new(395.0, 200.0), workspace::Edge::Right),
            (Pos2::new(200.0, 5.0), workspace::Edge::Top),
            (Pos2::new(200.0, 395.0), workspace::Edge::Bottom),
            (rect.center(), workspace::Edge::Center),
        ] {
            assert_eq!(workspace::drop_zone(rect, point).0, expected);
        }
    }
}
