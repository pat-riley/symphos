//! Original, self-contained factory scenes. Loading adds a copy to the project;
//! factory recipes never enter or overwrite the user's personal preset library.
use crate::{
    macros::{ParameterContext, ParameterSpec, Slot, scene::SceneMacros},
    modules::{ModuleKind, ModulePane},
    project::SceneState,
};
use serde_json::{Value, json};

pub struct Pack {
    pub name: &'static str,
    pub collection: &'static str,
    pub description: &'static str,
    pub colors: [[u8; 3]; 3],
    pub state: SceneState,
}
struct Control {
    field: &'static str,
    label: &'static str,
    range: [f64; 2],
    a: f64,
    b: f64,
}
fn control(field: &'static str, label: &'static str, range: [f64; 2], a: f64, b: f64) -> Control {
    Control {
        field,
        label,
        range,
        a,
        b,
    }
}
#[allow(clippy::too_many_arguments)] // Declarative factory recipe: identity, colors, geometry, controls.
fn make(
    name: &'static str,
    collection: &'static str,
    description: &'static str,
    colors: [[u8; 3]; 3],
    kind: ModuleKind,
    patch: Value,
    controls: Vec<Control>,
    background: [u8; 3],
) -> Pack {
    let mut pane = ModulePane::new(kind);
    let original = pane.copy_settings();
    let mut document = original
        .parameter_document()
        .expect("factory settings document");
    let object = document
        .as_object_mut()
        .unwrap()
        .values_mut()
        .next()
        .unwrap()
        .as_object_mut()
        .unwrap();
    for (key, value) in patch.as_object().unwrap() {
        assert!(
            object.contains_key(key) || matches!(key.as_str(), "palette" | "tunnel_motion"),
            "unknown factory field {key} for {kind:?}"
        );
        object.insert(key.clone(), value.clone());
    }
    pane.apply_macro_settings(
        &original
            .updated_parameters(document)
            .expect("valid factory recipe"),
    );
    let mut macros = SceneMacros::default();
    for (i, c) in controls.iter().enumerate() {
        let mut settings = pane.copy_settings();
        assert!(
            crate::macros::get(&settings, c.field).is_some(),
            "missing factory control {}",
            c.field
        );
        crate::macros::set(&mut settings, c.field, c.a);
        pane.apply_macro_settings(&settings);
        let mut parameter_label = c.field.replace('_', " ");
        parameter_label[..1].make_ascii_uppercase();
        macros.slots[i] = Slot {
            parameter: Some(ParameterSpec {
                field: c.field.into(),
                label: parameter_label,
                min: c.range[0],
                max: c.range[1],
                safe_min: c.range[0],
                safe_max: c.range[1],
                default: c.a,
                integer: false,
                logarithmic: false,
                scale: 1.0,
            }),
            target: Some(ParameterContext {
                external_id: None,
                pane: pane.instance_id().into(),
                kind,
            }),
            name: Some(c.label.into()),
            color: Some(colors[i % 3]),
            ..Default::default()
        };
    }
    macros
        .snapshots
        .capture(0, &macros.slots, std::slice::from_ref(&pane));
    for c in &controls {
        let mut s = pane.copy_settings();
        crate::macros::set(&mut s, c.field, c.b);
        pane.apply_macro_settings(&s);
    }
    macros
        .snapshots
        .capture(1, &macros.slots, std::slice::from_ref(&pane));
    macros.snapshots.recall(0, std::slice::from_mut(&mut pane));
    let state = SceneState {
        background: crate::background::Background {
            mode: crate::background::Mode::Color,
            start: background,
            ..Default::default()
        },
        macros: Some(macros),
        signals: Default::default(),
        panes: vec![pane.snapshot()],
        layout: Some(crate::workspace::Tile::Pane(0)),
        selected_pane: 0,
        analysis: Default::default(),
    };
    assert!(state.validate(), "invalid factory scene {name}");
    Pack {
        name,
        collection,
        description,
        colors,
        state,
    }
}
pub fn all() -> &'static [Pack] {
    static PACKS: std::sync::OnceLock<Vec<Pack>> = std::sync::OnceLock::new();
    PACKS.get_or_init(||vec![
        make("Solar Drift","Gravity studies","Amber cores and fine copper trails. Bass expands the cluster; morph from suspended calm to elastic eruptions.",[[255,178,81],[255,91,55],[141,49,74]],ModuleKind::Orbital,
            json!({"palette":"Ember","quality":1,"orb_color_start":[255,171,62],"orb_color_end":[255,49,55],"orb_color_mode":1,"orb_palette":7,"trails":0.14,"noise":0.18,"orb_rim":2.3,"orb_brightness":0.7,"zoom":1.05,"auto_orbit":true,"camera_orbit_speed":3.5}),
            vec![control("orb_audio_size","Pulse",[0.,2.],0.65,1.65),control("particle_spring","Return",[0.,30.],3.5,12.),control("field_expansion_boost","Release",[0.,3.],0.2,1.2),control("brightness","Radiance",[0.,3.],0.65,1.05)], [9,6,13]),
        make("Ion Garden","Gravity studies","A cool, restrained cloud around pearl spheres. Morph opens the field and lets particles rebound into longer electric paths.",[[62,224,218],[109,150,255],[211,237,255]],ModuleKind::Orbital,
            json!({"palette":"Ice","quality":1,"orb_color_start":[147,201,255],"orb_color_end":[210,255,243],"orb_color_mode":1,"orb_palette":7,"orb_brightness":0.55,"size":0.65,"noise":0.12,"orb_rim":1.6,"trails":0.18,"orb_gravity":20.,"zoom":1.05}),
            vec![control("orb_audio_size","Breath",[0.,2.],0.45,1.25),control("orb_scale","Core size",[0.1,5.],1.05,1.7),control("field_bounce","Elasticity",[0.,1.],0.45,0.95),control("particle_spring","Center pull",[0.,30.],4.,10.)],[3,10,18]),
        make("Copper Weave","Thread sculptures","Fine copper threads over warm paper. Spectrum reach pulls individual strands outward while the folded sculpture keeps its silhouette.",[[234,99,49],[164,54,37],[59,87,87]],ModuleKind::Filament,
            json!({"palette":"Ember","fine_strands":true,"dense_weave":true,"form":"Folds","audio_response":"Blend","strands":44,"detail":96,"line_width":0.8,"opacity":0.72,"breaks":0.08,"zoom":1.15,"auto_orbit":true,"orbit_speed":0.045}),
            vec![control("spectrum_reach","Reach",[0.,2.5],0.35,1.35),control("fold","Fold",[0.,0.75],0.28,0.68),control("twist","Twist",[-4.,4.],0.75,2.2),control("audio_bend","Bend",[0.,1.],0.2,0.65)],[226,215,190]),
        make("Centripetal Silk","Thread sculptures","Indigo silk spirals around a quiet center. Open the morph to deepen the vortex and stretch bright frequency-driven threads.",[[110,116,255],[74,215,218],[228,189,255]],ModuleKind::Filament,
            json!({"palette":"Ocean","fine_strands":true,"dense_weave":true,"form":"GravityWell","audio_response":"Blend","strands":40,"detail":112,"opacity":0.8,"line_width":0.8,"breaks":0.18,"zoom":1.15,"auto_orbit":true,"orbit_speed":0.06}),
            vec![control("spectrum_reach","Reach",[0.,2.5],0.3,1.2),control("central_pull","Gravity",[0.,1.],0.45,0.95),control("spiral_turns","Turns",[0.5,5.],2.,4.),control("circulation","Current",[0.,2.],0.3,0.9)],[6,8,21]),
        make("Pearl Tide","Spectral worlds","A pale wire sphere floating in deep blue. Frequency history moves across the surface; morph from a quiet globe into a rippled shell.",[[219,238,255],[78,147,206],[159,199,221]],ModuleKind::Sphere,
            json!({"palette":"Ice","style":"Wireframe","guides":false,"show_gizmo":false,"auto_orbit":true,"orbit_speed":0.06,"opacity":0.65,"rear_opacity":0.12,"line_width":0.7,"zoom":0.9,"seconds":3.5}),
            vec![control("displacement","Tide",[0.,3.],0.35,1.05),control("twist","Twist",[-180.,180.],12.,80.),control("brightness","Light",[0.,2.],0.75,1.2),control("stretch_y","Vertical",[0.2,3.],0.9,1.35)],[3,8,18]),
        make("Midnight Bloom","Spectral worlds","Layers of luminous spectral dust in violet and turquoise. Morph releases the surface into a loose cloud, then draws it back into focus.",[[110,87,255],[36,214,217],[249,161,226]],ModuleKind::SpectralBloom,
            json!({"palette":"Ultraviolet","bloom":{"fall":0.55,"idle_light":0.06,"cloud":0.28,"persistence":0.25,"chroma":0.15},"height":2.8,"pan_y":0.45,"quality":1,"guides":false,"show_gizmo":false,"auto_orbit":true,"orbit_speed":0.04,"layer_count":3,"color_a":[85,66,203],"color_b":[40,207,208],"color_c":[247,170,221],"zoom":1.1,"density":0.85,"opacity":0.85,"depth_of_field":false,"size":2.4}),
            vec![control("drift","Drift",[0.,3.],0.15,0.7),control("audio_scatter","Scatter",[0.,6.],0.45,1.8),control("return_strength","Return",[0.5,12.],3.,1.2),control("brightness","Glow",[0.,3.],0.75,1.15)],[7,4,18]),
        make("Alien Orchard","Imagined worlds","An impossible living crystal folds into thousands of branches. Violet edges, amber cores and frequency-driven generations reveal a slow, unfamiliar intelligence.",[[133,83,255],[46,222,208],[255,174,91]],ModuleKind::Asterion,
            json!({"form":0,"complexity":5.,"scale":1.1,"quality":1,"flow":0.25,"glow":1.0}),
            vec![control("thickness","Branches",[0.025,0.22],0.04,0.085),control("twist","Fold",[-3.,3.],0.4,1.5),control("reactivity","Pulse",[0.,2.],0.65,1.7),control("brightness","Light",[0.,4.],1.55,2.3)],[7,3,14]),
        make("Tidal Paradox","Imagined worlds","A blue-green membrane pours through its own aperture. Perforated surfaces twist with measured frequency energy while the internal current stays independent of the camera.",[[31,137,218],[39,224,194],[203,238,255]],ModuleKind::Undertow,
            json!({"form":0,"zoom":1.15,"quality":1,"roughness":0.24,"color_spread":1.0}),
            vec![control("flow","Current",[0.,2.],0.25,0.85),control("thickness","Membrane",[0.025,0.22],0.045,0.1),control("twist","Curl",[-3.,3.],0.55,1.8),control("glow","Halo",[0.,3.],0.5,1.5)],[2,9,15]),
        make("Brass Tapestry","Performance studies","A woven copper knot with a soft thread sheen. Open the folds and stretch the frequency-driven filaments over a deep petroleum-blue canvas.",[[47,145,137],[229,110,54],[255,225,178]],ModuleKind::Filament,
            json!({"palette":"CopperPatina","form":"Braided","shells":1,"strands":38,"detail":144,"fine_strands":true,"dense_weave":true,"line_width":1.8,"depth":0.95,"spread":0.15,"zoom":1.4,"opacity":0.91,"auto_orbit":true,"orbit_speed":4.0,"spectrum_mapping":"AlongStrands"}),
            vec![control("spectrum_reach","Reach",[0.,2.5],0.63,1.35),control("fold","Weave",[0.,0.75],0.28,0.65),control("audio_bend","Bend",[0.,1.],0.45,0.9),control("audio_expand","Breath",[0.,0.6],0.18,0.5)],[4,13,19]),
        make("Prismatic Chamber","Performance studies","A glowing crystal interference lattice in a spherical field. Animate the pressure nodes, tint and phase from a quiet glass volume into radiant color.",[[66,85,190],[40,220,207],[226,255,235]],ModuleKind::Hologram,
            json!({"palette":"Bioluminescence","form":6,"complexity":5.4,"zoom":1.05,"roughness":0.25,"specular":1.0,"rim":0.32,"quality":1,"auto_orbit":true,"orbit_speed":4.0}),
            vec![control("thickness","Node width",[0.025,0.22],0.075,0.14),control("flow","Phase",[0.,2.],0.35,1.3),control("reactivity","Drive",[0.,2.],0.8,1.9),control("brightness","Radiance",[0.,4.],1.7,2.7)],[3,5,15]),
        make("Violet Transit","Performance studies","Follow an axial stream of sound through a rotating double helix. Luminous waves travel down the tunnel like pulses through an optical fiber.",[[100,49,210],[241,76,218],[79,197,255]],ModuleKind::Tunnel,
            json!({"palette":"BlackLight","form":3,"quality":1,"tunnel_motion":{"axial":true,"travel_seconds":1.3,"band_detail":0.7},"roughness":0.3,"rim":0.65,"brightness":1.65,"auto_orbit":false}),
            vec![control("flow","Flight",[0.,2.],0.7,1.5),control("twist","Spiral",[-3.,3.],0.3,1.7),control("reactivity","Drive",[0.,2.],0.85,1.85),control("glow","Light",[0.,3.],0.55,1.35)],[5,2,14]),
    ])
}

pub fn show(ui: &mut egui::Ui, can_add: bool) -> Option<super::library::Command> {
    let mut command = None;
    ui.add_space(6.0);
    let visible: Vec<_> = all()
        .iter()
        .enumerate()
        .filter(|(_, p)| crate::visualizer_catalog::season::available(p.state.panes[0].kind))
        .collect();
    if visible.is_empty() {
        ui.label("Install Season 1 to add Imagined Worlds scenes.");
        return None;
    }
    egui::ScrollArea::vertical()
        .id_salt("factory-scene-packs")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut index = 0;
            while index < visible.len() {
                let collection = visible[index].1.collection;
                let count = visible[index..]
                    .iter()
                    .take_while(|(_, p)| p.collection == collection)
                    .count();
                if index != 0 {
                    ui.separator();
                }
                ui.strong(collection);
                let columns = ((ui.available_width() + 8.0) / 205.0).floor().max(1.0) as usize;
                let width = (ui.available_width() - 8.0 * (columns - 1) as f32) / columns as f32;
                for row in visible[index..index + count].chunks(columns) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        for &(i, pack) in row {
                            ui.push_id(i, |ui| {
                                egui::Frame::new()
                                    .fill(ui.visuals().widgets.inactive.bg_fill)
                                    .stroke(ui.visuals().widgets.inactive.bg_stroke)
                                    .corner_radius(3.0)
                                    .inner_margin(6.0)
                                    .show(ui, |ui| {
                                        let inner = (width - 14.0).max(1.0);
                                        ui.set_width(inner);
                                        let preview = thumbnail(ui, i);
                                        ui.image((
                                            preview.id(),
                                            egui::vec2(inner, inner * 9.0 / 16.0),
                                        ));
                                        ui.horizontal(|ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(pack.name).strong(),
                                                )
                                                .truncate(),
                                            );
                                        });
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(
                                                    pack.state.panes[0].kind.label(),
                                                )
                                                .weak(),
                                            )
                                            .truncate(),
                                        );
                                        ui.horizontal(|ui| {
                                            for color in pack.colors {
                                                let (rect, _) = ui.allocate_exact_size(
                                                    egui::Vec2::splat(12.0),
                                                    egui::Sense::hover(),
                                                );
                                                ui.painter().rect_filled(
                                                    rect,
                                                    2.0,
                                                    egui::Color32::from_rgb(
                                                        color[0], color[1], color[2],
                                                    ),
                                                );
                                            }
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .add_enabled(
                                                            can_add,
                                                            egui::Button::new("Add scene"),
                                                        )
                                                        .on_hover_text(pack.description)
                                                        .clicked()
                                                    {
                                                        command = Some(
                                                            super::library::Command::Factory(i),
                                                        );
                                                    }
                                                },
                                            );
                                        });
                                    })
                                    .response
                                    .on_hover_text(pack.description);
                            });
                        }
                    });
                }
                index += count;
            }
        });
    command
}
const PREVIEWS: [&[u8]; 11] = [
    include_bytes!("../../assets/scene-packs/scene-0.png"),
    include_bytes!("../../assets/scene-packs/scene-1.png"),
    include_bytes!("../../assets/scene-packs/scene-2.png"),
    include_bytes!("../../assets/scene-packs/scene-3.png"),
    include_bytes!("../../assets/scene-packs/scene-4.png"),
    include_bytes!("../../assets/scene-packs/scene-5.png"),
    include_bytes!("../../assets/scene-packs/scene-6.png"),
    include_bytes!("../../assets/scene-packs/scene-7.png"),
    include_bytes!("../../assets/scene-packs/scene-8.png"),
    include_bytes!("../../assets/scene-packs/scene-9.png"),
    include_bytes!("../../assets/scene-packs/scene-10.png"),
];
fn preview_image(index: usize) -> egui::ColorImage {
    let image = image::load_from_memory(PREVIEWS[index])
        .expect("shipped factory preview")
        .into_rgba8();
    egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    )
}

pub(crate) fn scene_preview(index: usize) -> Option<super::library::Preview> {
    let image = preview_image(index);
    super::library::Preview::capture(
        &image,
        egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(image.size[0] as f32, image.size[1] as f32),
        ),
        1.0,
    )
}

pub(crate) fn thumbnail(ui: &egui::Ui, index: usize) -> egui::TextureHandle {
    let key = egui::Id::new(("factory-scene-thumbnail", index));
    if let Some(texture) = ui.data(|d| d.get_temp::<egui::TextureHandle>(key)) {
        return texture;
    }
    let texture = ui.ctx().load_texture(
        format!("factory-scene-{index}"),
        preview_image(index),
        egui::TextureOptions::LINEAR,
    );
    ui.data_mut(|d| d.insert_temp(key, texture.clone()));
    texture
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_factory_scene_is_portable_valid_and_has_working_morphs() {
        assert_eq!(all().len(), PREVIEWS.len());
        for (index, pack) in all().iter().enumerate() {
            assert!(scene_preview(index).is_some_and(|p| p.valid()));
            assert!(pack.state.validate(), "{}", pack.name);
            let serialized = serde_json::to_vec(&pack.state).unwrap();
            assert!(serialized.len() < 500_000);
            let restored: SceneState = serde_json::from_slice(&serialized).unwrap();
            assert!(restored.validate());
            let mut panes = pack
                .state
                .panes
                .iter()
                .map(|saved| {
                    let mut p = ModulePane::new(saved.kind);
                    p.restore(saved);
                    p
                })
                .collect::<Vec<_>>();
            let mut macros = pack.state.macros.clone().unwrap();
            assert_eq!(macros.snapshots.matched(), 4);
            // Every point on a factory knob must be usable, including its ends.
            // A wider descriptor silently saturates in settings normalization.
            for slot in &macros.slots {
                let Some(spec) = &slot.parameter else {
                    continue;
                };
                for value in [spec.safe_min, spec.safe_max] {
                    let mut settings = panes[0].copy_settings();
                    crate::macros::set(&mut settings, &spec.field, value);
                    panes[0].apply_macro_settings(&settings);
                    let actual =
                        crate::macros::get(&panes[0].copy_settings(), &spec.field).unwrap();
                    assert!(
                        (actual - value).abs() < 0.0001,
                        "{}: {} clamps {value} to {actual}",
                        pack.name,
                        spec.field
                    );
                }
            }
            for t in [0., 0.25, 0.5, 0.75, 1.] {
                macros.snapshots.morph(t, &mut panes);
                let state = SceneState {
                    panes: panes.iter().map(|p| p.snapshot()).collect(),
                    macros: Some(macros.clone()),
                    ..pack.state.clone()
                };
                assert!(state.validate(), "{} at {t}", pack.name);
            }
        }
    }
}
