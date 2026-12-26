//! Starting looks for a newly added sketch. Saved projects still deserialize
//! the exact settings they authored, and palette preferences can override color.
use super::{ModuleKind, ModulePane, Palette};

pub(super) fn initial_palette(kind: ModuleKind) -> Palette {
    use ModuleKind::*;
    match kind {
        Waterfall | Filament => Palette::CopperPatina,
        Sphere | Cymatics | Undertow => Palette::Bioluminescence,
        Cylinder | Cathedral => Palette::LiquidMetal,
        Rings | Rings2 | Strata | Resonance => Palette::Alpenglow,
        Flux | Orbital | SpectralBloom => Palette::CoralReef,
        Asterion | ParticleWaves => Palette::BlackLight,
        _ => kind.studio_palette(),
    }
}

// Each look is applied by the owning renderer, using its typed settings. The
// creation path is separate from serde defaults for old, partial settings.
pub(super) fn apply(pane: &mut ModulePane) {
    use ModuleKind::*;
    match pane.kind {
        Waterfall => pane.waterfall.studio_look(),
        Sphere => pane.sphere.studio_look(),
        Cylinder => pane.cylinder.studio_look(),
        Rings => pane.rings.orbital_look(),
        Resonance => pane.resonance.studio_look(),
        Flux => pane.flux.studio_look(),
        Strata => pane.strata.studio_look(),
        Veroni => pane.veroni.studio_look(),
        Orbital => pane.orbital.studio_look(),
        Cymatics => pane.cymatics.studio_look(),
        ParticleWaves => pane.particle_waves.studio_look(),
        SpectralBloom => pane.spectral_bloom.studio_look(),
        Cathedral => pane.cathedral.studio_look(),
        Asterion => pane.asterion.studio_look(),
        Filament | Undertow | Tunnel | Hologram | Aurelia | Floraison | Plume | Caldera
        | Cymatics2 | Rings2 => {
            pane.registered.studio_look(pane.kind);
        }
        _ => {}
    }
}
