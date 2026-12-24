use eframe::egui_wgpu::{self, wgpu};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use symphos_visuals::dream::{Frame, Gpu, Library};
#[derive(Clone)]
pub(in crate::modules) struct View(Arc<Mutex<Option<(wgpu::TextureFormat, Gpu)>>>, Shader);
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Shader {
    Season,
    Studio,
    Aurelia,
    Caldera,
    Floraison,
}
#[derive(Default)]
struct Libraries(HashMap<(wgpu::TextureFormat, Shader), Library>);
impl View {
    pub fn floraison() -> Self {
        Self(Default::default(), Shader::Floraison)
    }
    pub fn caldera() -> Self {
        Self(Default::default(), Shader::Caldera)
    }
    pub fn aurelia() -> Self {
        Self(Default::default(), Shader::Aurelia)
    }
    pub(super) fn dream(kind: super::Kind) -> Self {
        let shader = match kind {
            super::Kind::Tunnel | super::Kind::Hologram => Shader::Studio,
            _ => Shader::Season,
        };
        Self(Default::default(), shader)
    }
    pub fn show(&self, ui: &egui::Ui, rect: egui::Rect, frame: Frame, quality: usize) {
        let Some(format) =
            ui.data(|d| d.get_temp::<wgpu::TextureFormat>(egui::Id::new("visual-output-format")))
        else {
            return;
        };
        let pixels = rect.size() * ui.ctx().pixels_per_point();
        let cap = [640.0_f32, 960.0, 1440.0, 2160.0][quality.min(3)];
        let native = ui
            .data(|d| d.get_temp::<bool>(egui::Id::new("full-resolution-shaders")))
            .unwrap_or(false);
        let scale = if native {
            1.
        } else {
            (cap / pixels.x.max(pixels.y).max(1.0)).min(1.0)
        };
        let size = [
            (pixels.x * scale).round().max(1.0) as u32,
            (pixels.y * scale).round().max(1.0) as u32,
        ];
        ui.painter().add(egui_wgpu::Callback::new_paint_callback(
            rect,
            Draw {
                view: self.clone(),
                frame,
                size,
                format,
            },
        ));
    }
}
struct Draw {
    view: View,
    frame: Frame,
    size: [u32; 2],
    format: wgpu::TextureFormat,
}
impl egui_wgpu::CallbackTrait for Draw {
    fn prepare(
        &self,
        d: &wgpu::Device,
        q: &wgpu::Queue,
        _: &egui_wgpu::ScreenDescriptor,
        e: &mut wgpu::CommandEncoder,
        r: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if r.get::<Libraries>().is_none() {
            r.insert(Libraries::default());
        }
        let libraries = r.get_mut::<Libraries>().unwrap();
        let shader = self.view.1;
        let l = libraries.0.entry((self.format, shader)).or_insert_with(|| {
            let source = match shader {
                Shader::Floraison => return Library::floraison(d, self.format),
                Shader::Caldera => symphos_visuals::dream::CALDERA_SHADER,
                Shader::Aurelia => symphos_visuals::dream::AURELIA_SHADER,
                Shader::Studio => symphos_visuals::dream::STUDIO_SHADER,
                Shader::Season => crate::visualizer_catalog::season::shader(),
            };
            Library::new(d, self.format, source)
        });
        let mut state = self.view.0.lock().unwrap_or_else(|e| e.into_inner());
        if state
            .as_ref()
            .is_none_or(|(format, g)| *format != self.format || g.size != self.size)
        {
            *state = Some((self.format, Gpu::new(d, l, self.size)));
        }
        state.as_ref().unwrap().1.prepare(q, e, l, &self.frame);
        Vec::new()
    }
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        p: &mut wgpu::RenderPass<'static>,
        r: &egui_wgpu::CallbackResources,
    ) {
        if let Some((format, g)) = self
            .view
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            let shader = self.view.1;
            g.paint(&r.get::<Libraries>().unwrap().0[&(*format, shader)], p);
        }
    }
}
