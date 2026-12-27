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
    pub(super) fn share_instrument(&mut self, id: Option<&str>) {
        #[cfg(target_os = "macos")]
        let path = crate::project_menu::choose_json(
            id.is_some(),
            if id.is_some() {
                "Instrument.symphos-preset.json"
            } else {
                ""
            },
            true,
        );
        #[cfg(not(target_os = "macos"))]
        let path = {
            let mut dialog = std::process::Command::new("zenity");
            dialog.args(["--file-selection", "--file-filter=Symphos preset | *.json"]);
            if id.is_some() {
                dialog.args([
                    "--save",
                    "--confirm-overwrite",
                    "--filename=Instrument.symphos-preset.json",
                ]);
            }
            dialog
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| std::path::PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
        };
        let Some(path) = path else {
            return;
        };
        if let Some(id) = id {
            if let Some(p) = self.storage.presets.iter().find(|p| p.id == id) {
                self.storage.notice = p.export_instrument(&path).err();
            }
        } else {
            self.import_instrument(&path);
        }
    }
    fn import_instrument(&mut self, path: &std::path::Path) {
        match self.storage.import_instrument(path) {
            Ok(kind) => {
                self.manager.reveal_instrument(kind);
            }
            Err(error) => self.storage.notice = Some(error),
        }
    }
    pub(super) fn place_preset(&mut self, id: &str, target: usize, edge: Edge) {
        let Some(preset) = self.storage.presets.iter().find(|p| p.id == id) else {
            return;
        };
        let PresetContent::Component(settings) = &preset.content else {
            return;
        };
        let kind = settings.kind();
        if !crate::visualizer_catalog::season::creatable(kind) {
            return;
        }
        let n = self.open_panes().len();
        let replace = n > 0 && edge == Edge::Center;
        if !replace && n >= MAX_PANES {
            self.storage.notice =
                Some("All panes are in use. Drop on the center of a pane to replace it.".into());
            return;
        }
        self.begin_edit(true);
        if replace && self.panes[target].kind == kind {
            self.selected_pane = target;
            self.pane_highlighted = true;
        } else {
            self.add_component(kind, target, edge);
        }
        if replace || self.open_panes().len() > n {
            self.studio.master_view = false;
            self.studio.pane_views.remove(&self.selected_pane);
            self.inspecting_macro = None;
            self.inspecting_signal = false;
            self.studio.inspecting_mix = false;
            self.apply_preset(id);
        }
        self.finish_edit();
    }

    pub(super) fn library_browser(&mut self, ui: &mut egui::Ui, rect: Rect) {
        use workspace_ui::BrowserTab::*;
        let (body, actions) = self
            .manager
            .browser_frame(ui, rect, &self.theme, &self.storage);
        self.manager_actions(actions);
        if ui.rect_contains_pointer(rect)
            && let Some(path) =
                ui.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_owned()))
        {
            if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            {
                self.import_instrument(&path);
            } else {
                self.media_browser.import(ui.ctx(), path);
                self.manager.show_media();
            }
        }
        if self.manager.browser_tab == Colors {
            self.colors_drawer(ui, body);
            return;
        }
        let mut controls = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(body)
                .id_salt("browser-controls"),
        );
        controls.set_clip_rect(body.intersect(ui.clip_rect()));
        let tab = self.manager.browser_tab;
        if tab == Projects {
            let mut refresh = false;
            egui::Frame::new()
                .inner_margin(5)
                .show(&mut controls, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Open…").clicked() {
                            self.project_action(ui.ctx(), crate::project_menu::Action::Open);
                        }
                        refresh = ui.button("Refresh").clicked();
                        #[cfg(target_os = "macos")]
                        if ui
                            .button("Show Library")
                            .on_hover_text(self.storage.dir.display().to_string())
                            .clicked()
                            && let Err(e) = std::process::Command::new("/usr/bin/open")
                                .arg(&self.storage.dir)
                                .spawn()
                        {
                            self.storage.notice = Some(e.to_string());
                        }
                    });
                });
            workspace_ui::sidebar_rule(&mut controls, body);
            let files = self.project_browser.project_rows(
                &self.storage.dir,
                controls.ctx().cumulative_frame_nr(),
                refresh,
            );
            let open = self.manager.projects(&mut controls, &self.theme, files);
            if let Some(path) = open {
                self.request_project_replacement(ui.ctx(), crate::project::Replacement::Open(path));
            }
            return;
        }
        if tab == Presets {
            egui::Frame::new()
                .inner_margin(5)
                .show(&mut controls, |ui| {
                    if ui.button("Import preset…").clicked() {
                        self.share_instrument(None);
                    }
                });
        }
        let media = matches!(tab, Media | User | Project | Collection(_));
        if matches!(tab, Media | User | Project) {
            egui::Frame::new()
                .inner_margin(6)
                .show(&mut controls, |ui| {
                    if tab != Project {
                        self.media_browser.import_controls(ui);
                    } else {
                        ui.weak("Project media");
                    }
                    if self.media_browser.picking_for.is_some() {
                        ui.weak("Choose an asset · Esc to cancel");
                    }
                });
        } else if self.tiles.is_some() {
            egui::Frame::new()
                .inner_margin(5)
                .show(&mut controls, |ui| {
                    self.instrument_controls(ui);
                });
        }
        workspace_ui::sidebar_rule(&mut controls, body);
        let catalog = media.then(|| {
            let mut c = if matches!(tab, Media | Project | Collection(_)) {
                crate::media::catalog(&self.scenes, &self.panes)
            } else {
                crate::media::Catalog {
                    images: vec![],
                    files: vec![],
                    disk: vec![],
                }
            };
            if matches!(tab, Collection(_)) {
                // Only disk assets have persistent IDs for collection tags.
                c.images.clear();
                c.files.clear();
            }
            if tab != Project {
                for file in &self.storage.browser.media {
                    if !c.disk.contains(file) {
                        c.disk.push(file.clone());
                    }
                }
            }
            c
        });
        let results = controls.available_rect_before_wrap();
        let actions = self.manager.results(
            &mut controls,
            results,
            &self.theme,
            &self.storage,
            catalog.as_ref(),
            self.media_browser.picking_kind,
        );
        self.manager_actions(actions);
    }

    fn instrument_controls(&mut self, ui: &mut egui::Ui) {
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

        let label = active.map_or_else(
            || pane.display_name().into_owned(),
            |p| format!("{}{}", p.name, if same(p) { "" } else { "  •" }),
        );
        let mut change = 0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            let height = 22.;
            if step_button(ui, !presets.is_empty(), -1, height) {
                change = -1;
            }
            if step_button(ui, !presets.is_empty(), 1, height) {
                change = 1;
            }
            if ui
                .add_sized(
                    [(ui.available_width() - height - 3.).max(24.), height],
                    egui::Button::new(label).truncate().frame(false),
                )
                .on_hover_text(format!("Show presets for {}", pane.display_name()))
                .clicked()
            {
                self.manager.reveal_instrument(pane.kind);
            }
            let save = ui.add(egui::Button::new("").min_size(Vec2::splat(height)));
            icons::browser_icon(
                ui,
                save.rect,
                Icon::Save,
                ui.style().interact(&save).fg_stroke.color,
            );
            if save
                .help_text(format!("Save {} as a new preset…", pane.display_name()))
                .clicked()
            {
                self.manager.begin_save(&self.storage, Scope::Component);
            }
        });
        if change != 0 {
            let id = workspace_ui::cycle(&presets, active.map_or("", |p| p.id.as_str()), change);
            self.apply_preset(&id);
        }
    }
}
