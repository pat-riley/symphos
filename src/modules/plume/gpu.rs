//! One buffer per submitted view. A preview and a recording of the same
//! current can have different projections within the same queue submission.
use eframe::egui_wgpu::{self, wgpu};
use std::{collections::HashMap, sync::OnceLock};
use symphos_visuals::plume::{Library, Stroke};

#[derive(Default)]
struct Libraries(HashMap<wgpu::TextureFormat, Library>);
struct Draw {
    strokes: Vec<Stroke>,
    buffer: OnceLock<wgpu::Buffer>,
    format: wgpu::TextureFormat,
}
pub(super) fn show(ui: &egui::Ui, rect: egui::Rect, strokes: Vec<Stroke>) {
    let Some(format) =
        ui.data(|d| d.get_temp::<wgpu::TextureFormat>(egui::Id::new("visual-output-format")))
    else {
        return;
    };
    ui.painter().add(egui_wgpu::Callback::new_paint_callback(
        rect,
        Draw {
            strokes,
            buffer: OnceLock::new(),
            format,
        },
    ));
}
impl egui_wgpu::CallbackTrait for Draw {
    fn prepare(
        &self,
        d: &wgpu::Device,
        _: &wgpu::Queue,
        _: &egui_wgpu::ScreenDescriptor,
        _: &mut wgpu::CommandEncoder,
        r: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if r.get::<Libraries>().is_none() {
            r.insert(Libraries::default());
        }
        let lib = r
            .get_mut::<Libraries>()
            .unwrap()
            .0
            .entry(self.format)
            .or_insert_with(|| Library::new(d, self.format));
        self.buffer.get_or_init(|| lib.upload(d, &self.strokes));
        Vec::new()
    }
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        p: &mut wgpu::RenderPass<'static>,
        r: &egui_wgpu::CallbackResources,
    ) {
        if let Some(b) = self.buffer.get() {
            r.get::<Libraries>().unwrap().0[&self.format].draw(p, b, self.strokes.len() as u32);
        }
    }
}
