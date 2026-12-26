//! Shared dropdown chrome. Styling is local so fields and other buttons keep their layout.
use egui::{Color32, FontId, InnerResponse, Ui, WidgetText, containers::menu};

pub struct ComboBox(egui::ComboBox, Option<f32>);
impl ComboBox {
    pub fn from_id_salt(id: impl egui::AsIdSalt) -> Self {
        Self(egui::ComboBox::from_id_salt(id).truncate(), None)
    }
    pub fn control_height(mut self, height: f32) -> Self {
        self.1 = Some(height);
        self
    }
    pub fn close_behavior(mut self, behavior: egui::PopupCloseBehavior) -> Self {
        self.0 = self.0.close_behavior(behavior);
        self
    }
    pub fn selected_text(mut self, text: impl Into<WidgetText>) -> Self {
        self.0 = self.0.selected_text(text);
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.0 = self.0.width(width);
        self
    }
    pub fn height(mut self, height: f32) -> Self {
        self.0 = self.0.height(height);
        self
    }
    pub fn truncate(mut self) -> Self {
        self.0 = self.0.truncate();
        self
    }
    pub fn show_ui<R>(
        self,
        ui: &mut Ui,
        contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<Option<R>> {
        self.show(ui, false, contents)
    }

    pub(crate) fn show_in_bar<R>(
        self,
        ui: &mut Ui,
        contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<Option<R>> {
        self.show(ui, true, contents)
    }

    fn show<R>(
        self,
        ui: &mut Ui,
        in_bar: bool,
        contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<Option<R>> {
        let base = ui.visuals().panel_fill;
        let text = ui.visuals().text_color();
        let accent = ui.visuals().hyperlink_color;
        ui.scope(|ui| {
            if !in_bar {
                button_style(ui.style_mut(), base, text, false);
            }
            if let Some(height) = self.1 {
                ui.spacing_mut().interact_size.y = height;
            }
            self.0
                .popup_style(egui::style::StyleModifier::new(move |style| {
                    popup_style(style, base, text, accent);
                }))
                .show_ui(ui, |ui| {
                    ui.with_layout(
                        egui::Layout::top_down_justified(egui::Align::LEFT),
                        contents,
                    )
                    .inner
                })
        })
        .inner
    }
}

fn blend(a: Color32, b: Color32, amount: f32) -> Color32 {
    a.lerp_to_gamma(b, amount)
}
fn surface(style: &egui::Style, base: Color32) -> Color32 {
    blend(
        base,
        if style.visuals.dark_mode {
            Color32::BLACK
        } else {
            Color32::WHITE
        },
        0.24,
    )
}

fn button_style(style: &mut egui::Style, base: Color32, text: Color32, in_bar: bool) {
    let fill = if in_bar {
        blend(base, text, 0.055)
    } else {
        surface(style, base)
    };
    style.override_font_id = Some(FontId::proportional(11.0));
    style.spacing.button_padding = egui::vec2(5.0, 2.0);
    style.spacing.interact_size.y = if in_bar { 19.0 } else { 20.0 };
    style.spacing.icon_width = 9.0;
    style.spacing.icon_spacing = 3.0;
    let visuals = &mut style.visuals;
    for (widget, amount) in [
        (&mut visuals.widgets.inactive, 0.0),
        (&mut visuals.widgets.hovered, 0.08),
        (&mut visuals.widgets.active, 0.14),
        (&mut visuals.widgets.open, 0.11),
    ] {
        widget.bg_fill = blend(fill, text, amount);
        widget.weak_bg_fill = widget.bg_fill;
        widget.bg_stroke = if in_bar {
            egui::Stroke::NONE
        } else {
            egui::Stroke::new(1.0, blend(fill, text, 0.10 + amount))
        };
        widget.fg_stroke.color = text;
        widget.corner_radius = egui::CornerRadius::same(1);
        widget.expansion = 0.0;
    }
}

pub(crate) fn transport_style(ui: &mut Ui, theme: &crate::theme::AppTheme) {
    let style = ui.style_mut();
    style.visuals.panel_fill = theme.navigation;
    style.spacing.item_spacing.x = 2.0;
    style.spacing.interact_size.x = 20.0;
    button_style(
        style,
        theme.navigation,
        blend(theme.foreground, theme.muted, 0.35),
        true,
    );
}

pub(crate) fn popup_style(style: &mut egui::Style, base: Color32, text: Color32, accent: Color32) {
    let fill = surface(style, base);
    style.override_font_id = Some(FontId::proportional(11.0));
    style.spacing.menu_margin = egui::Margin::same(3);
    style.spacing.interact_size.y = 20.0;
    style.spacing.item_spacing = egui::vec2(4.0, 0.0);
    style.spacing.button_padding = egui::vec2(6.0, 2.0);
    style.compact_menu_style = true;
    let v = &mut style.visuals;
    v.override_text_color = None;
    v.window_fill = fill;
    v.panel_fill = fill;
    v.window_stroke = egui::Stroke::new(1.0, blend(fill, text, 0.15));
    v.menu_corner_radius = egui::CornerRadius::same(3);
    v.popup_shadow = egui::epaint::Shadow {
        offset: [0, 2],
        blur: 6,
        spread: 0,
        color: Color32::from_black_alpha(72),
    };
    v.selection.bg_fill = blend(fill, accent, 0.15);
    v.selection.stroke = egui::Stroke::new(
        1.0,
        blend(accent, text, if v.dark_mode { 0.2 } else { 0.6 }),
    );
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, blend(fill, text, 0.12));
    v.widgets.noninteractive.fg_stroke.color = text;
    for (widget, amount) in [
        (&mut v.widgets.inactive, 0.0),
        (&mut v.widgets.hovered, 0.09),
        (&mut v.widgets.active, 0.14),
        (&mut v.widgets.open, 0.09),
    ] {
        widget.bg_fill = blend(fill, text, amount);
        widget.weak_bg_fill = widget.bg_fill;
        widget.bg_stroke = egui::Stroke::NONE;
        widget.fg_stroke.color = text;
        widget.corner_radius = egui::CornerRadius::same(1);
        widget.expansion = 0.0;
    }
}

fn menu_config(ui: &Ui) -> menu::MenuConfig {
    let base = ui.visuals().panel_fill;
    let text = ui.visuals().text_color();
    let accent = ui.visuals().hyperlink_color;
    menu::MenuConfig::new().style(egui::style::StyleModifier::new(move |style| {
        popup_style(style, base, text, accent);
    }))
}

pub(crate) fn menu_button<R>(
    ui: &mut Ui,
    label: impl Into<WidgetText>,
    contents: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<Option<R>> {
    let label = label.into();
    if menu::is_in_menu(ui) {
        return ui.menu_button(label, contents);
    }
    let (response, inner) = menu::MenuButton::new(label)
        .config(menu_config(ui))
        .ui(ui, contents);
    InnerResponse::new(inner.map(|i| i.inner), response)
}

pub(crate) fn context_popup<'a>(ui: &Ui, popup: egui::Popup<'a>) -> egui::Popup<'a> {
    let config = menu_config(ui);
    popup.style(config.style.clone()).info(
        egui::UiStackInfo::new(egui::UiKind::Menu)
            .with_tag_value(menu::MenuConfig::MENU_CONFIG_TAG, config),
    )
}

pub(crate) fn menu_separator(ui: &mut Ui) {
    ui.scope(|ui| {
        ui.visuals_mut().widgets.noninteractive.bg_stroke = egui::Stroke::new(
            1.0,
            blend(ui.visuals().panel_fill, ui.visuals().text_color(), 0.16),
        );
        ui.add(egui::Separator::default().spacing(7.0));
    });
}

/// Parameter assignment editors use the same surface and scale as the inspector.
pub(crate) fn editor_popup<'a>(
    ui: &Ui,
    popup: egui::Popup<'a>,
    theme: &crate::theme::AppTheme,
) -> egui::Popup<'a> {
    popup.frame(
        egui::Frame::popup(ui.style())
            .fill(theme.navigation)
            .stroke(egui::Stroke::new(
                1.0,
                theme.foreground.gamma_multiply(0.18),
            ))
            .corner_radius(3.0)
            .inner_margin(8.0),
    )
}
