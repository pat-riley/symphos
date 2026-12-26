//! Blend premultiplied pane textures directly on the GPU. Only the final
//! composite is read back, and only when a movie is being recorded.
use crate::layers::Layer;
use eframe::egui_wgpu::wgpu as w;

pub struct Mixer {
    pipelines: [w::RenderPipeline; 5],
    sampler: w::Sampler,
    layout: w::BindGroupLayout,
    destination_pipeline: w::RenderPipeline,
    bloom_pipeline: w::RenderPipeline,
    blur_pipeline: w::RenderPipeline,
    destination_layout: w::BindGroupLayout,
    backdrop: Option<(w::Texture, w::BindGroup)>,
}
const UNIFORM_BYTES: u64 = 112;
pub struct Input {
    buffer: w::Buffer,
    source: w::TextureView,
    group: w::BindGroup,
    filtered: Option<w::BindGroup>,
    bloom: Option<w::TextureView>,
    blur: Option<w::TextureView>,
    values: Option<[f32; 28]>,
}
impl Input {
    fn group(&self) -> &w::BindGroup {
        self.filtered.as_ref().unwrap_or(&self.group)
    }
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
        // All blend modes use the same resources. Reordering layers or editing
        // blend mode can reuse a single binding per source texture.
        let layout = device.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
            label: Some("Layer resources"),
            entries: &[
                w::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: w::ShaderStages::FRAGMENT,
                    ty: w::BindingType::Texture {
                        sample_type: w::TextureSampleType::Float { filterable: true },
                        view_dimension: w::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                w::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: w::ShaderStages::FRAGMENT,
                    ty: w::BindingType::Sampler(w::SamplerBindingType::Filtering),
                    count: None,
                },
                w::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: w::ShaderStages::VERTEX_FRAGMENT,
                    ty: w::BindingType::Buffer {
                        ty: w::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: w::BufferSize::new(UNIFORM_BYTES),
                    },
                    count: None,
                },
                Self::texture_entry(3),
                Self::texture_entry(4),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&w::PipelineLayoutDescriptor {
            label: Some("Layer pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipelines = [
            w::BlendFactor::OneMinusSrcAlpha,
            w::BlendFactor::One,
            w::BlendFactor::OneMinusSrc,
            w::BlendFactor::Src,
            w::BlendFactor::OneMinusConstant,
        ]
        .map(|dst_factor| {
            let mut blend = w::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
            blend.color.dst_factor = dst_factor;
            if dst_factor == w::BlendFactor::Src {
                blend.color.src_factor = w::BlendFactor::Zero;
            }
            if dst_factor == w::BlendFactor::OneMinusConstant {
                // Interpolate premultiplied color AND coverage. An alpha-over
                // would expose the destination through transparent pixels at t=0.
                blend.color.src_factor = w::BlendFactor::Constant;
                blend.alpha = blend.color;
            }
            device.create_render_pipeline(&w::RenderPipelineDescriptor {
                label: Some("Layer blend"),
                layout: Some(&pipeline_layout),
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
        let destination_layout = device.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
            label: Some("Blend backdrop"),
            entries: &[w::BindGroupLayoutEntry {
                binding: 0,
                visibility: w::ShaderStages::FRAGMENT,
                ty: w::BindingType::Texture {
                    sample_type: w::TextureSampleType::Float { filterable: false },
                    view_dimension: w::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let destination_pipeline_layout =
            device.create_pipeline_layout(&w::PipelineLayoutDescriptor {
                label: Some("Destination-aware blend layout"),
                bind_group_layouts: &[Some(&layout), Some(&destination_layout)],
                immediate_size: 0,
            });
        let destination_pipeline = device.create_render_pipeline(&w::RenderPipelineDescriptor {
            label: Some("Destination-aware blend"),
            layout: Some(&destination_pipeline_layout),
            vertex: w::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(w::FragmentState {
                module: &shader,
                entry_point: Some("destination_blend"),
                compilation_options: Default::default(),
                targets: &[Some(w::ColorTargetState {
                    format: w::TextureFormat::Bgra8Unorm,
                    blend: None,
                    write_mask: w::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let filter_pipeline = |entry| {
            device.create_render_pipeline(&w::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                vertex: w::VertexState {
                    module: &shader,
                    entry_point: Some("filter_vertex"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(w::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    targets: &[Some(w::ColorTargetState {
                        format: w::TextureFormat::Bgra8Unorm,
                        blend: None,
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
        };
        let bloom_pipeline = filter_pipeline("bloom_prefilter");
        let blur_pipeline = filter_pipeline("blur_prefilter");
        Self {
            pipelines,
            sampler,
            layout,
            destination_pipeline,
            destination_layout,
            backdrop: None,
            bloom_pipeline,
            blur_pipeline,
        }
    }
    fn texture_entry(binding: u32) -> w::BindGroupLayoutEntry {
        w::BindGroupLayoutEntry {
            binding,
            visibility: w::ShaderStages::FRAGMENT,
            ty: w::BindingType::Texture {
                sample_type: w::TextureSampleType::Float { filterable: true },
                view_dimension: w::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        }
    }
    fn group(
        &self,
        device: &w::Device,
        buffer: &w::Buffer,
        source: &w::TextureView,
        bloom: &w::TextureView,
        blur: &w::TextureView,
    ) -> w::BindGroup {
        device.create_bind_group(&w::BindGroupDescriptor {
            label: Some("Layer texture and effects"),
            layout: &self.layout,
            entries: &[
                w::BindGroupEntry {
                    binding: 0,
                    resource: w::BindingResource::TextureView(source),
                },
                w::BindGroupEntry {
                    binding: 1,
                    resource: w::BindingResource::Sampler(&self.sampler),
                },
                w::BindGroupEntry {
                    binding: 2,
                    resource: buffer.as_entire_binding(),
                },
                w::BindGroupEntry {
                    binding: 3,
                    resource: w::BindingResource::TextureView(bloom),
                },
                w::BindGroupEntry {
                    binding: 4,
                    resource: w::BindingResource::TextureView(blur),
                },
            ],
        })
    }
    pub fn input(&self, device: &w::Device, view: &w::TextureView) -> Input {
        let buffer = device.create_buffer(&w::BufferDescriptor {
            size: UNIFORM_BYTES,
            usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
            label: Some("Layer transform"),
            mapped_at_creation: false,
        });
        Input {
            group: self.group(device, &buffer, view, view, view),
            source: view.clone(),
            filtered: None,
            bloom: None,
            blur: None,
            buffer,
            values: None,
        }
    }

    /// Only the light halo is calculated at quarter resolution. This avoids
    /// 24 highlight samples per 4K output pixel while leaving the underlying
    /// visualization and final grading at native resolution.
    pub fn prepare(
        &self,
        device: &w::Device,
        queue: &w::Queue,
        encoder: &mut w::CommandEncoder,
        input: &mut Input,
        layer: Layer,
        time: f64,
    ) {
        let fx = layer.fx.active();
        let bloom = fx.bloom > 0.;
        let blur = fx.blur > 0.;
        if !bloom && !blur {
            return;
        }
        Self::uniforms(queue, input, layer, time);
        let allocate = |label, divisor| {
            let size = input.source.texture().size();
            device
                .create_texture(&w::TextureDescriptor {
                    label: Some(label),
                    size: w::Extent3d {
                        width: size.width.div_ceil(divisor),
                        height: size.height.div_ceil(divisor),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: w::TextureDimension::D2,
                    format: w::TextureFormat::Bgra8Unorm,
                    usage: w::TextureUsages::RENDER_ATTACHMENT | w::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let mut rebound = false;
        if bloom && input.bloom.is_none() {
            input.bloom = Some(allocate("Bloom highlight halo", 4));
            rebound = true;
        }
        if blur && input.blur.is_none() {
            input.blur = Some(allocate("Soft focus intermediate", 2));
            rebound = true;
        }
        if rebound {
            input.filtered = Some(self.group(
                device,
                &input.buffer,
                &input.source,
                input.bloom.as_ref().unwrap_or(&input.source),
                input.blur.as_ref().unwrap_or(&input.source),
            ));
        }
        for (active, target, pipeline) in [
            (bloom, input.bloom.as_ref(), &self.bloom_pipeline),
            (blur, input.blur.as_ref(), &self.blur_pipeline),
        ] {
            if active && let Some(view) = target {
                let mut pass = encoder.begin_render_pass(&w::RenderPassDescriptor {
                    label: Some("Layer effect filter"),
                    color_attachments: &[Some(w::RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: w::Operations {
                            load: w::LoadOp::Clear(w::Color::TRANSPARENT),
                            store: w::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                pass.set_pipeline(pipeline);
                // The prepass always uses the original source group. No
                // render target is also bound as an input texture.
                pass.set_bind_group(0, &input.group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
    }
    fn uniforms(queue: &w::Queue, input: &mut Input, layer: Layer, time: f64) {
        let Layer {
            opacity,
            scale,
            x,
            y,
            blend,
            ..
        } = layer.bounded();
        let fx = layer.fx.active();
        let values = [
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
            if fx.grain > 0. {
                (time * 120.).floor() as f32
            } else {
                0.
            },
            blend.shader_index() as f32,
            fx.bloom_radius,
            fx.bloom_threshold,
            fx.blur,
            fx.blur_radius,
            fx.chromatic,
            fx.hue_mix,
            fx.hue_degrees.to_radians().sin(),
            fx.hue_degrees.to_radians().cos(),
            fx.posterize,
            fx.posterize_levels.round(),
            fx.kaleidoscope,
            fx.kaleidoscope_segments.round(),
            fx.kaleidoscope_rotation.to_radians(),
            0.,
            0.,
            0.,
        ];
        if input.values != Some(values) {
            queue.write_buffer(
                &input.buffer,
                0,
                values.map(f32::to_ne_bytes).as_flattened(),
            );
            input.values = Some(values);
        }
    }

    pub fn crossfade(
        &self,
        pass: &mut w::RenderPass<'_>,
        queue: &w::Queue,
        previous: &mut Input,
        weight: f32,
    ) {
        Self::uniforms(queue, previous, Layer::default(), 0.);
        let v = f64::from(weight);
        pass.set_blend_constant(w::Color {
            r: v,
            g: v,
            b: v,
            a: v,
        });
        pass.set_pipeline(&self.pipelines[4]);
        pass.set_bind_group(0, previous.group(), &[]);
        pass.draw(0..3, 0..1);
    }

    pub fn blend(
        &self,
        pass: &mut w::RenderPass<'_>,
        queue: &w::Queue,
        input: &mut Input,
        layer: Layer,
        time: f64,
    ) {
        debug_assert!(!layer.blend.advanced());
        Self::uniforms(queue, input, layer, time);
        pass.set_pipeline(&self.pipelines[layer.blend.shader_index() as usize]);
        pass.set_bind_group(0, input.group(), &[]);
        pass.draw(0..3, 0..1);
    }

    pub fn clear_backdrop(&mut self) {
        self.backdrop = None;
    }

    // Copy the accumulated mix only when a layer needs its destination pixels.
    // All destination-aware layers reuse one GPU texture, with no CPU readback.
    #[allow(clippy::too_many_arguments)]
    pub fn blend_advanced(
        &mut self,
        device: &w::Device,
        queue: &w::Queue,
        encoder: &mut w::CommandEncoder,
        destination: &w::TextureView,
        input: &mut Input,
        layer: Layer,
        time: f64,
    ) {
        let size = destination.texture().size();
        if self
            .backdrop
            .as_ref()
            .is_none_or(|(texture, _)| texture.size() != size)
        {
            let texture = device.create_texture(&w::TextureDescriptor {
                label: Some("Accumulated layers"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: w::TextureDimension::D2,
                format: w::TextureFormat::Bgra8Unorm,
                usage: w::TextureUsages::COPY_DST | w::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            let group = device.create_bind_group(&w::BindGroupDescriptor {
                label: Some("Accumulated layers input"),
                layout: &self.destination_layout,
                entries: &[w::BindGroupEntry {
                    binding: 0,
                    resource: w::BindingResource::TextureView(&view),
                }],
            });
            self.backdrop = Some((texture, group));
        }
        let (backdrop, group) = self.backdrop.as_ref().unwrap();
        encoder.copy_texture_to_texture(
            destination.texture().as_image_copy(),
            backdrop.as_image_copy(),
            size,
        );
        Self::uniforms(queue, input, layer, time);
        let mut pass = encoder.begin_render_pass(&w::RenderPassDescriptor {
            label: Some("Destination-aware layer"),
            color_attachments: &[Some(w::RenderPassColorAttachment {
                view: destination,
                depth_slice: None,
                resolve_target: None,
                ops: w::Operations {
                    load: w::LoadOp::Load,
                    store: w::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.destination_pipeline);
        pass.set_bind_group(0, input.group(), &[]);
        pass.set_bind_group(1, group, &[]);
        pass.draw(0..3, 0..1);
    }
}
