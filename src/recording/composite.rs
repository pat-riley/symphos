//! Blend premultiplied pane textures directly on the GPU. Only the final
//! composite is read back, and only when a movie is being recorded.
use crate::layers::{Blend, Layer};
use eframe::egui_wgpu::wgpu as w;

pub struct Mixer {
    pipelines: [w::RenderPipeline; 4],
    sampler: w::Sampler,
}
pub struct Input {
    buffer: w::Buffer,
    groups: [w::BindGroup; 4],
}
impl Mixer {
    pub fn new(device: &w::Device) -> Self {
        let shader = device.create_shader_module(w::ShaderModuleDescriptor {
            label: Some("Scene layers"),
            source: w::ShaderSource::Wgsl(include_str!("composite.wgsl").into()),
        });
        let sampler = device.create_sampler(&w::SamplerDescriptor {
            mag_filter: w::FilterMode::Linear,
            min_filter: w::FilterMode::Linear,
            ..Default::default()
        });
        let pipelines = [
            w::BlendFactor::OneMinusSrcAlpha,
            w::BlendFactor::One,
            w::BlendFactor::OneMinusSrc,
            w::BlendFactor::Src,
        ]
        .map(|dst_factor| {
            let mut blend = w::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
            blend.color.dst_factor = dst_factor;
            if dst_factor == w::BlendFactor::Src {
                blend.color.src_factor = w::BlendFactor::Zero;
            }
            device.create_render_pipeline(&w::RenderPipelineDescriptor {
                label: Some("Layer blend"),
                layout: None,
                vertex: w::VertexState {
                    module: &shader,
                    entry_point: Some("vertex"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(w::FragmentState {
                    module: &shader,
                    entry_point: Some("fragment"),
                    targets: &[Some(w::ColorTargetState {
                        format: w::TextureFormat::Bgra8Unorm,
                        blend: Some(blend),
                        write_mask: w::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        });
        Self { pipelines, sampler }
    }
    pub fn input(&self, device: &w::Device, view: &w::TextureView) -> Input {
        let buffer = device.create_buffer(&w::BufferDescriptor {
            size: 48,
            usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
            label: Some("Layer transform"),
            mapped_at_creation: false,
        });
        let groups = self.pipelines.each_ref().map(|pipeline| {
            device.create_bind_group(&w::BindGroupDescriptor {
                label: Some("Layer texture"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[
                    w::BindGroupEntry {
                        binding: 0,
                        resource: w::BindingResource::TextureView(view),
                    },
                    w::BindGroupEntry {
                        binding: 1,
                        resource: w::BindingResource::Sampler(&self.sampler),
                    },
                    w::BindGroupEntry {
                        binding: 2,
                        resource: buffer.as_entire_binding(),
                    },
                ],
            })
        });
        Input { buffer, groups }
    }
    pub fn blend(
        &self,
        pass: &mut w::RenderPass<'_>,
        queue: &w::Queue,
        input: &Input,
        layer: Layer,
        time: f64,
    ) {
        let Layer {
            opacity,
            scale,
            x,
            y,
            blend,
            ..
        } = layer.bounded();
        let index = match blend {
            Blend::Normal => 0,
            Blend::Add => 1,
            Blend::Screen => 2,
            Blend::Multiply => 3,
        };
        let fx = layer.fx.active();
        queue.write_buffer(
            &input.buffer,
            0,
            [
                opacity,
                scale,
                x,
                y,
                fx.exposure.exp2(),
                fx.contrast,
                fx.saturation,
                fx.bloom,
                fx.grain,
                fx.vignette,
                (time * 120.).floor() as f32,
                f32::from(blend == Blend::Multiply),
            ]
            .map(f32::to_ne_bytes)
            .as_flattened(),
        );
        pass.set_pipeline(&self.pipelines[index]);
        pass.set_bind_group(0, &input.groups[index], &[]);
        pass.draw(0..3, 0..1);
    }
}
