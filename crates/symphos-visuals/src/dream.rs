//! Shared offscreen rendering for fullscreen fields and instanced surface meshes.
use wgpu::{self as w, util::DeviceExt};
pub const LEGACY_SHADER: &str = include_str!("dream_legacy.wgsl");
pub const BUNDLED_SHADER: &str = concat!(
    include_str!("gradient.wgsl"),
    "\n",
    include_str!("dream.wgsl")
);
pub const FLORAISON_SHADER: &str = concat!(
    include_str!("gradient.wgsl"),
    "\n",
    include_str!("fields.wgsl"),
    "\n",
    include_str!("floraison.wgsl")
);
pub const CALDERA_SHADER: &str = concat!(
    include_str!("gradient.wgsl"),
    "\n",
    include_str!("fields.wgsl"),
    "\n",
    include_str!("spectral_history.wgsl"),
    "\n",
    include_str!("caldera.wgsl")
);
pub const AURELIA_SHADER: &str = concat!(
    include_str!("gradient.wgsl"),
    "\n",
    include_str!("fields.wgsl"),
    "\n",
    include_str!("spectral_history.wgsl"),
    "\n",
    include_str!("aurelia.wgsl")
);
pub const STUDIO_SHADER: &str = concat!(
    include_str!("gradient.wgsl"),
    "\n",
    include_str!("fields.wgsl"),
    "\n",
    include_str!("spectral_history.wgsl"),
    "\n",
    include_str!("tunnel.wgsl"),
    "\n",
    include_str!("hologram.wgsl"),
    "\n",
    include_str!("studio.wgsl")
);
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Frame {
    pub clock: [f32; 4],
    pub shape: [f32; 4],
    pub motion: [f32; 4],
    pub audio: [f32; 4],
    pub view: [f32; 4],
    pub axis_x: [f32; 4],
    pub axis_y: [f32; 4],
    pub axis_z: [f32; 4],
    pub light: [f32; 4],
    pub color: [f32; 4],
    pub gradient: [[f32; 4]; 8],
    pub palette: [f32; 4],
    pub bands: [[f32; 4]; 24],
    pub history: [[[u32; 4]; 6]; 24],
    pub gradient_positions: [[f32; 4]; 2],
}
pub struct Library {
    grid: Option<(w::Buffer, u32)>,
    field: w::RenderPipeline,
    composite: w::RenderPipeline,
    uniform_layout: w::BindGroupLayout,
    image_layout: w::BindGroupLayout,
    sampler: w::Sampler,
    pub format: w::TextureFormat,
}
impl Library {
    pub fn new(d: &w::Device, format: w::TextureFormat, shader_source: &str) -> Self {
        Self::create(d, format, shader_source, false)
    }
    pub fn floraison(d: &w::Device, format: w::TextureFormat) -> Self {
        Self::create(d, format, FLORAISON_SHADER, true)
    }
    fn create(d: &w::Device, format: w::TextureFormat, shader_source: &str, mesh: bool) -> Self {
        // Every petal, filament and bud deforms the same small parameter grid.
        // Reuse shared vertices across triangles and across all panes.
        let grid = mesh.then(|| {
            let mut indices = Vec::new();
            for row in 0..16u16 {
                for col in 0..12 {
                    let a = row * 13 + col;
                    indices.extend([a, a + 1, a + 13, a + 13, a + 1, a + 14]);
                }
            }
            (
                d.create_buffer_init(&w::util::BufferInitDescriptor {
                    label: Some("Surface grid"),
                    contents: bytemuck::cast_slice(&indices),
                    usage: w::BufferUsages::INDEX,
                }),
                indices.len() as u32,
            )
        });
        let uniform_layout = d.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
            label: Some("Dream sculptures uniform"),
            entries: &[w::BindGroupLayoutEntry {
                binding: 0,
                visibility: w::ShaderStages::VERTEX_FRAGMENT,
                ty: w::BindingType::Buffer {
                    ty: w::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let image_layout = d.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
            label: Some("Dream sculptures image"),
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
            ],
        });
        let shader = d.create_shader_module(w::ShaderModuleDescriptor {
            label: Some("Dream sculptures"),
            source: w::ShaderSource::Wgsl(shader_source.into()),
        });
        let blit = d.create_shader_module(w::ShaderModuleDescriptor {
            label: Some("Dream composite"),
            source: w::ShaderSource::Wgsl(include_str!("cymatics_blit.wgsl").into()),
        });
        let make = |shader: &w::ShaderModule,
                    layout: &w::BindGroupLayout,
                    target,
                    blend,
                    surface: bool| {
            let pipeline_layout = d.create_pipeline_layout(&w::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            d.create_render_pipeline(&w::RenderPipelineDescriptor {
                label: Some("Dream sculpture pass"),
                layout: Some(&pipeline_layout),
                vertex: w::VertexState {
                    module: shader,
                    entry_point: Some(if surface { "surface" } else { "vertex" }),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(w::FragmentState {
                    module: shader,
                    entry_point: Some("fragment"),
                    targets: &[Some(w::ColorTargetState {
                        format: target,
                        blend,
                        write_mask: w::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: surface.then_some(w::DepthStencilState {
                    format: w::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(w::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: w::MultisampleState {
                    count: if surface { 4 } else { 1 },
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            })
        };
        let field = make(
            &shader,
            &uniform_layout,
            w::TextureFormat::Rgba8Unorm,
            None,
            mesh,
        );
        let composite = make(
            &blit,
            &image_layout,
            format,
            Some(w::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            false,
        );
        let sampler = d.create_sampler(&w::SamplerDescriptor {
            mag_filter: w::FilterMode::Linear,
            min_filter: w::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            grid,
            field,
            composite,
            uniform_layout,
            image_layout,
            sampler,
            format,
        }
    }
}
pub struct Gpu {
    uniform: w::Buffer,
    bindings: w::BindGroup,
    view: w::TextureView,
    samples: Option<(w::TextureView, w::TextureView)>,
    image: w::BindGroup,
    pub size: [u32; 2],
}
impl Gpu {
    pub fn new(d: &w::Device, l: &Library, size: [u32; 2]) -> Self {
        let uniform = d.create_buffer_init(&w::util::BufferInitDescriptor {
            label: Some("Dream frame"),
            contents: bytemuck::bytes_of(&<Frame as bytemuck::Zeroable>::zeroed()),
            usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
        });
        let bindings = d.create_bind_group(&w::BindGroupDescriptor {
            label: None,
            layout: &l.uniform_layout,
            entries: &[w::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let texture = d.create_texture(&w::TextureDescriptor {
            label: Some("Bounded dream target"),
            size: w::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: w::TextureDimension::D2,
            format: w::TextureFormat::Rgba8Unorm,
            usage: w::TextureUsages::RENDER_ATTACHMENT | w::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let samples = l.grid.as_ref().map(|_| {
            let attachment = |format| {
                d.create_texture(&w::TextureDescriptor {
                    label: Some("Surface MSAA"),
                    size: texture.size(),
                    mip_level_count: 1,
                    sample_count: 4,
                    dimension: w::TextureDimension::D2,
                    format,
                    // Neither sample attachment lives beyond this pass.
                    usage: w::TextureUsages::RENDER_ATTACHMENT
                        | w::TextureUsages::TRANSIENT_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&Default::default())
            };
            (
                attachment(texture.format()),
                attachment(w::TextureFormat::Depth32Float),
            )
        });
        let image = d.create_bind_group(&w::BindGroupDescriptor {
            label: None,
            layout: &l.image_layout,
            entries: &[
                w::BindGroupEntry {
                    binding: 0,
                    resource: w::BindingResource::TextureView(&view),
                },
                w::BindGroupEntry {
                    binding: 1,
                    resource: w::BindingResource::Sampler(&l.sampler),
                },
            ],
        });
        Self {
            uniform,
            bindings,
            samples,
            view,
            image,
            size,
        }
    }
    pub fn prepare(&self, q: &w::Queue, e: &mut w::CommandEncoder, l: &Library, frame: &Frame) {
        q.write_buffer(&self.uniform, 0, bytemuck::bytes_of(frame));
        let mut p = e.begin_render_pass(&w::RenderPassDescriptor {
            label: Some("Dream sculpture"),
            color_attachments: &[Some(w::RenderPassColorAttachment {
                view: self.samples.as_ref().map_or(&self.view, |s| &s.0),
                depth_slice: None,
                resolve_target: self.samples.as_ref().map(|_| &self.view),
                ops: w::Operations {
                    load: w::LoadOp::Clear(w::Color::TRANSPARENT),
                    store: if self.samples.is_some() {
                        w::StoreOp::Discard
                    } else {
                        w::StoreOp::Store
                    },
                },
            })],
            depth_stencil_attachment: self.samples.as_ref().map(|(_, depth)| {
                w::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(w::Operations {
                        load: w::LoadOp::Clear(1.),
                        store: w::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_pipeline(&l.field);
        p.set_bind_group(0, &self.bindings, &[]);
        if let Some((grid, n)) = &l.grid {
            p.set_index_buffer(grid.slice(..), w::IndexFormat::Uint16);
            p.draw_indexed(0..*n, 0, 0..frame.clock[3] as u32);
        } else {
            p.draw(0..3, 0..1);
        }
    }
    pub fn paint(&self, l: &Library, p: &mut w::RenderPass<'_>) {
        p.set_pipeline(&l.composite);
        p.set_bind_group(0, &self.image, &[]);
        p.draw(0..3, 0..1);
    }
}
