//! The top strip only edits the selected instrument. Scene and layout commands
//! have independent entry points so cycling cannot replace the performance.
use super::*;

fn step_button(ui: &mut egui::Ui, enabled: bool, delta: isize, size: f32) -> bool {
    let (text, hint) = if delta < 0 {
        ("‹", "Previous instrument preset")
    } else {
        ("›", "Next instrument preset")
    };
    let response = ui
        .add_enabled(enabled, egui::Button::new(text).min_size(Vec2::splat(size)))
        .on_hover_text(hint);
    #[cfg(test)]
    ui.data_mut(|d| d.insert_temp(egui::Id::new(("instrument-step", delta)), response.rect));
    response.clicked()
}

impl SymphosApp {
    pub(super) fn instrument_toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| self.instrument_controls(ui));
    }

    fn instrument_controls(&mut self, ui: &mut egui::Ui) {
        let ids = self.open_panes();
        if ids.is_empty() {
            if ui.button("+ Add instrument").clicked() {
                self.manager
                    .toggle_browser(workspace_ui::BrowserTab::Visualizers);
            }
            return;
        }

        let height = ui.available_height().min(workspace_ui::NAV_CONTROL_HEIGHT);
        ui.spacing_mut().item_spacing.x = 2.;
        let master = self.studio.inspecting_mix && self.studio.fx_target.is_none();
        let pane = &self.panes[self.selected_pane];
        let target = if master {
            "Master".into()
        } else if !pane.channel_name().is_empty() {
            pane.channel_name().into()
        } else {
            pane.visualizer_name()
        };
        let width = ((ui.available_width() - height * 3. - 10.) * 0.39).clamp(56., 186.);
        let mut selected = self.selected_pane;
        let picker = crate::dropdown::ComboBox::from_id_salt("instrument-picker")
            .control_height(height)
            .width(width)
            .selected_text(target.as_ref())
            .show_ui(ui, |ui| {
                ui.set_min_width(200.);
                for (index, &id) in ids.iter().enumerate() {
                    let name = self.panes[id].display_name();
                    if ui
                        .selectable_label(
                            !master && id == selected,
                            format!("{}  {name}", index + 1),
                        )
                        .clicked()
                    {
                        selected = id;
                        ui.close();
                        return true;
                    }
                }
                false
            });
        picker
            .response
            .on_hover_text("Choose the instrument to edit");
        if picker.inner == Some(true) {
            let inspector_open = self.sidebar_open;
            self.inspect_panel(selected);
            self.sidebar_open = inspector_open;
        } else if master {
            ui.add(egui::Label::new("Choose an instrument to browse presets").truncate());
            return;
        }

        let pane = &self.panes[self.selected_pane];
        let presets = self
            .storage
            .instrument_presets(pane.kind, pane.external.active.as_deref());
        let settings = pane.copy_settings();
        let same = |p: &workspace::Preset| matches!(&p.content, PresetContent::Component(s) if **s == settings);
        // Two instances can use different presets, even if they share a type.
        // On project reopen infer the matching preset from its saved settings.
        let active = presets
            .iter()
            .copied()
            .find(|p| Some(&p.id) == pane.instrument_preset.as_ref())
            .or_else(|| {
                presets
                    .iter()
                    .copied()
                    .find(|p| p.id == self.storage.active && same(p))
            })
            .or_else(|| presets.iter().copied().find(|p| same(p)));
        self.manager.instrument_id = active.map(|p| p.id.clone());
        let title = active.map_or_else(
            || "Browse presets".to_owned(),
            |p| format!("{}{}", p.name, if same(p) { "" } else { "  •" }),
        );
        let previous = step_button(ui, !presets.is_empty(), -1, height);
        let room = (ui.available_width() - 2. * height - 6.).max(32.);
        let browser = ui
            .scope(|ui| {
                ui.spacing_mut().button_padding.x = if room > 120. { 22. } else { 4. };
                ui.add_sized([room, height], egui::Button::new(&title).truncate())
            })
            .inner;
        let tip = browser.rect.right_center() - Vec2::new(13., 0.);
        if browser.rect.width() > 120. {
            ui.painter().line(
                vec![
                    tip - Vec2::new(4., 2.),
                    tip + Vec2::new(0., 2.),
                    tip + Vec2::new(4., -2.),
                ],
                Stroke::new(1.2, self.theme.muted),
            );
        }
        #[cfg(test)]
        ui.data_mut(|d| d.insert_temp(egui::Id::new("instrument-browser"), browser.rect));
        if browser
            .on_hover_text(format!(
                "Browse {} presets · {title}",
                pane.visualizer_name()
            ))
            .clicked()
        {
            self.manager.open_presets(Scope::Component);
        }
        let next = step_button(ui, !presets.is_empty(), 1, height);
        if icons::sized_button(
            ui,
            Icon::Save,
            false,
            height,
            "Save a new instrument preset…",
        )
        .clicked()
        {
            self.manager.begin_save(&self.storage, Scope::Component);
        }
        if previous || next {
            let id = workspace_ui::cycle(
                &presets,
                active.map_or("", |p| p.id.as_str()),
                if previous { -1 } else { 1 },
            );
            self.apply_preset(&id);
        }
    }
}
