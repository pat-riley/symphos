//! Pane-local native instances. Dormant slots retain only creative settings,
//! including when a macro addresses a visualizer that is currently offstage.
use super::{
    AnalysisFrame, AppTheme, ModuleKind, ModuleSettings, Palette, SettingsSection, camera,
};
use egui::{Rect, Ui};
use std::time::Instant;

pub(crate) struct Registration {
    pub id: &'static str,
    pub kind: ModuleKind,
    pub(super) defaults: fn() -> ModuleSettings,
    pub(super) normalize: fn(&mut ModuleSettings),
    pub(super) create: fn(&ModuleSettings) -> Box<dyn Instance>,
    pub(super) sections: &'static [SettingsSection],
}

pub(super) trait Instance {
    fn snapshot(&self) -> ModuleSettings;
    fn apply(&mut self, settings: &ModuleSettings);
    fn controls(&mut self, ui: &mut Ui);
    fn current_palette(&self) -> Palette;
    fn set_palette(&mut self, palette: Palette);
    fn studio_look(&mut self);
    fn camera(&mut self) -> Option<&mut dyn camera::Controlled>;
    fn clear_input(&mut self);
    fn draw(&mut self, ctx: Draw<'_>, camera: &mut camera::Runtime);
}

pub(super) struct Draw<'a> {
    pub ui: &'a mut Ui,
    pub rect: Rect,
    pub audio: &'a AnalysisFrame,
    pub theme: &'a AppTheme,
    pub now: Instant,
    pub live: bool,
    pub frozen: bool,
}

pub(crate) const FACTORIES: &[&Registration] = &[
    &super::dream::UNDERTOW,
    &super::dream::TUNNEL,
    &super::dream::HOLOGRAM,
    &super::filament::REGISTRATION,
    &super::media_component::IMAGE,
    &super::media_component::VIDEO,
    &super::magno::REGISTRATION,
    &super::aurelia::REGISTRATION,
    &super::floraison::REGISTRATION,
    &super::plume::REGISTRATION,
    &super::caldera::REGISTRATION,
    &super::cymatics2::REGISTRATION,
    &super::rings::RINGS2,
];

enum State {
    Dormant(Box<ModuleSettings>),
    Live(Box<dyn Instance>),
}

struct Slot {
    factory: &'static Registration,
    state: State,
}

impl Slot {
    fn live(&mut self) -> &mut dyn Instance {
        if let State::Dormant(settings) = &self.state {
            self.state = State::Live((self.factory.create)(settings));
        }
        match &mut self.state {
            State::Live(instance) => instance.as_mut(),
            State::Dormant(_) => unreachable!("activated above"),
        }
    }

    fn suspend(&mut self) {
        if let State::Live(instance) = &self.state {
            self.state = State::Dormant(Box::new(instance.snapshot()));
        }
    }
}

pub(super) struct Instances(Vec<Slot>);
impl Default for Instances {
    fn default() -> Self {
        Self(
            crate::visualizer_catalog::builtin()
                .factories
                .iter()
                .map(|&factory| Slot {
                    state: State::Dormant(Box::new((factory.defaults)())),
                    factory,
                })
                .collect(),
        )
    }
}
impl Instances {
    fn slot(&mut self, kind: ModuleKind) -> &mut Slot {
        self.0
            .iter_mut()
            .find(|s| s.factory.kind == kind)
            .expect("registered module")
    }
    pub fn camera(&mut self, kind: ModuleKind) -> Option<&mut dyn camera::Controlled> {
        self.0
            .iter_mut()
            .find(|slot| slot.factory.kind == kind)?
            .live()
            .camera()
    }
    pub fn live(&mut self, kind: ModuleKind) -> &mut dyn Instance {
        self.slot(kind).live()
    }
    pub fn studio_look(&mut self, kind: ModuleKind) {
        self.live(kind).studio_look();
    }
    pub fn snapshot(&self, kind: ModuleKind) -> ModuleSettings {
        let slot = self
            .0
            .iter()
            .find(|s| s.factory.kind == kind)
            .expect("registered module");
        match &slot.state {
            State::Dormant(settings) => (**settings).clone(),
            State::Live(instance) => instance.snapshot(),
        }
    }
    pub fn apply(&mut self, settings: &ModuleSettings) {
        let slot = self.slot(settings.kind());
        match &mut slot.state {
            State::Live(instance) => instance.apply(settings),
            State::Dormant(saved) => {
                saved.as_mut().clone_from(settings);
                (slot.factory.normalize)(saved);
            }
        }
    }
    pub fn reset_settings(&mut self, kind: ModuleKind) {
        let slot = self.slot(kind);
        slot.state = State::Dormant(Box::new((slot.factory.defaults)()));
    }
    pub fn clear_input(&mut self) {
        for slot in &mut self.0 {
            if let State::Live(instance) = &mut slot.state {
                instance.clear_input();
            }
        }
    }
    pub fn suspend_except(&mut self, active: Option<ModuleKind>) {
        for slot in &mut self.0 {
            if Some(slot.factory.kind) != active {
                slot.suspend();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{macros, modules::ModulePane, project::Project, signals};

    #[test]
    fn copper_weave_morph_and_camera_edits_are_isolated_across_filament_instances() {
        let mut project = Project::decode(include_bytes!(
            "../../tests/fixtures/copper-weave-v2.symphos.json"
        ))
        .unwrap();
        let scene = &mut project.scenes.current_mut().unwrap().state;
        let kind = ModuleKind::Filament;
        let mut panes = [ModulePane::new(kind), ModulePane::new(kind)];
        panes[0].restore(&scene.panes[0]);
        let scene_macros = scene.macros.as_mut().unwrap();
        assert_eq!(scene_macros.snapshots.position, 0.52);
        assert_eq!(scene_macros.snapshots.matched(), 4);
        assert_eq!(
            scene_macros.slots[0].target.as_ref().unwrap().pane,
            panes[0].instance_id()
        );
        for pane in &mut panes {
            pane.registered.live(kind);
        }
        let original = panes[0].copy_settings();
        let mut second = panes[1].copy_settings();
        assert!(macros::set_many(
            &mut second,
            &[("strands".into(), 19.), ("yaw".into(), 1.9)]
        ));
        panes[1].apply_macro_settings(&second);
        assert_eq!(panes[0].copy_settings(), original);
        scene_macros.snapshots.recall(1, &mut panes);
        assert!(
            (macros::get(&panes[0].copy_settings(), "spectrum_reach").unwrap() - 1.35).abs() < 1e-6
        );
        assert_eq!(panes[1].copy_settings(), second);
        panes[1].registered.suspend_except(None);
        assert_eq!(panes[1].registered.live(kind).snapshot(), second);
        scene.panes = panes.iter().map(ModulePane::snapshot).collect();
        scene.layout = Some(crate::workspace::Tile::split(
            crate::workspace::Axis::Horizontal,
            0.5,
            crate::workspace::Tile::Pane(0),
            crate::workspace::Tile::Pane(1),
        ));
        let path =
            std::env::temp_dir().join(format!("symphos-copper-pilot-{}.json", std::process::id()));
        project.save(&path).unwrap();
        let reopened = Project::open(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(
            reopened.scenes.current().unwrap().state.panes,
            project.scenes.current().unwrap().state.panes
        );
        assert_eq!(
            reopened.scenes.current().unwrap().state.macros,
            project.scenes.current().unwrap().state.macros
        );
    }

    #[test]
    fn old_tidal_project_restores_live_and_dormant_mappings_and_reopens() {
        // Frozen v2 project from bd4e8dd, with a scene mapping, pane bank and A/B looks.
        let mut project = Project::decode(include_bytes!(
            "../../tests/fixtures/undertow-v2.symphos.json"
        ))
        .unwrap();
        let scene = &mut project.scenes.current_mut().unwrap().state;
        let mut pane = ModulePane::new(ModuleKind::Spectrum);
        pane.restore(&scene.panes[0]);
        let id = pane.instance_id().to_owned();
        let kind = ModuleKind::Undertow;
        assert!(matches!(
            pane.registered.slot(kind).state,
            State::Dormant(_)
        ));
        let scene_macros = scene.macros.as_mut().unwrap();
        let slot = &scene_macros.slots[0];
        assert_eq!(slot.target.as_ref().unwrap().pane, id);
        assert_eq!(pane.macros.banks[kind as usize][0], *slot);
        assert_eq!(scene_macros.snapshots.matched(), 4);

        // A scene morph may target an inactive visualizer. It must not allocate its renderer.
        pane.kind = ModuleKind::Spectrum;
        scene_macros
            .snapshots
            .morph(0.5, std::slice::from_mut(&mut pane));
        assert_eq!(pane.kind, ModuleKind::Spectrum);
        assert!((macros::get(&pane.settings_for(kind), "flow").unwrap() - 0.55).abs() < 1e-6);
        assert!(matches!(
            pane.registered.slot(kind).state,
            State::Dormant(_)
        ));

        pane.kind = kind;
        pane.registered.live(kind);
        pane.set_scene_macros(scene_macros);
        let mut signal = signals::Snapshot::default();
        signal.values.insert(
            slot.signal.unwrap(),
            signals::Sample {
                value: 1.,
                availability: 1.,
                ..Default::default()
            },
        );
        let mut effective = pane.copy_settings();
        let restore = pane
            .performance_state()
            .apply(kind, &mut effective, Some(&signal));
        pane.apply_macro_settings(&effective);
        assert!((macros::get(&pane.copy_settings(), "flow").unwrap() - 1.25).abs() < 1e-6);
        assert!(macros::set_many(&mut effective, &restore));
        pane.apply_macro_settings(&effective);
        pane.registered.suspend_except(None);
        let resumed = pane.registered.live(kind).snapshot();
        assert!((macros::get(&resumed, "flow").unwrap() - 0.55).abs() < 1e-6);
        scene.panes[0] = pane.snapshot();

        let reopened = Project::decode(&serde_json::to_vec(&project).unwrap()).unwrap();
        let loaded = &reopened.scenes.current().unwrap().state;
        assert_eq!(loaded.panes, project.scenes.current().unwrap().state.panes);
        assert_eq!(
            loaded.macros,
            project.scenes.current().unwrap().state.macros
        );
        assert_eq!(loaded.panes[0].instance_id, id);
        let mut second = ModulePane::new(kind);
        second.restore(&loaded.panes[0]);
        let mut looks = loaded.macros.as_ref().unwrap().snapshots.clone();
        looks.recall(1, std::slice::from_mut(&mut second));
        assert!((macros::get(&second.copy_settings(), "flow").unwrap() - 0.85).abs() < 1e-6);
        assert_eq!(pane.copy_settings(), resumed);
    }
}
