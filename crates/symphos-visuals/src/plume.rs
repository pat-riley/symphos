//! Depth-sorted soft brush strokes drawn directly into the pane at native
//! resolution. A single batch includes the optional paper behind the river.
use wgpu::{self as w, util::DeviceExt};
pub const SHADER: &str = include_str!("plume.wgsl");

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Stroke {
    pub position: [f32; 4], // center xy, sort depth, projected angle
    pub shape: [f32; 4],    // half length, radius, blur radius, edge
    pub color: [f32; 4],    // unmultiplied sRGB
    pub finish: [f32; 4],   // light, grain, curvature, viewport aspect
}

pub struct Library(w::RenderPipeline);
impl Library {
    pub fn new(device: &w::Device, format: w::TextureFormat) -> Self {
        let module = device.create_shader_module(w::ShaderModuleDescriptor {
            label: Some("Plume brush"),
            source: w::ShaderSource::Wgsl(SHADER.into()),
        });
        let attributes = w::vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4,3=>Float32x4];
        Self(device.create_render_pipeline(&w::RenderPipelineDescriptor {
            label: Some("Plume"),
            layout: None,
            vertex: w::VertexState {
                module: &module,
                entry_point: Some("vertex"),
                buffers: &[Some(w::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Stroke>() as u64,
                    step_mode: w::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(w::FragmentState {
                module: &module,
                entry_point: Some("fragment"),
                targets: &[Some(w::ColorTargetState {
                    format,
                    blend: Some(w::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: w::ColorWrites::ALL,
                })],
                compilation_options: w::PipelineCompilationOptions {
                    constants: &[("SRGB", f64::from(format.is_srgb()))],
                    ..Default::default()
                },
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        }))
    }
    pub fn upload(&self, d: &w::Device, strokes: &[Stroke]) -> w::Buffer {
        d.create_buffer_init(&w::util::BufferInitDescriptor {
            label: Some("Plume strokes"),
            contents: bytemuck::cast_slice(strokes),
            usage: w::BufferUsages::VERTEX,
        })
    }
    pub fn draw(&self, pass: &mut w::RenderPass<'_>, buffer: &w::Buffer, count: u32) {
        pass.set_pipeline(&self.0);
        pass.set_vertex_buffer(0, buffer.slice(..));
        pass.draw(0..6, 0..count);
    }
}
