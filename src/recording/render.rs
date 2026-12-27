//! One full-resolution render, reused for the workspace preview and recording.
use super::{Stats, Video};
use eframe::egui_wgpu::{self, wgpu};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
    mpsc::SyncSender,
};
/// Transfer the mapped staging buffer to the worker. A row-aligned source
/// can go straight to the encoder's pixel pool, including padded portrait
/// rows. Dropping a late frame also returns its buffer to the same pool.
pub(super) enum Pixels {
    Mapped {
        buffer: wgpu::Buffer,
        stride: usize,
        pool: Arc<Mutex<Vec<wgpu::Buffer>>>,
    },
    #[cfg(test)]
    Packed(Vec<u8>),
}
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
impl Pixels {
    pub(super) fn with_bytes<T>(
        &self,
        f: impl FnOnce(&[u8], usize) -> Result<T, String>,
    ) -> Result<T, String> {
        match self {
            Self::Mapped { buffer, stride, .. } => {
                let view = buffer
                    .slice(..)
                    .get_mapped_range()
                    .map_err(|_| "Could not read recording frame.")?;
                f(&view, *stride)
            }
            #[cfg(test)]
            Self::Packed(bytes) => f(bytes, 0),
        }
    }
    #[cfg(test)]
    fn packed(&self, width: usize) -> Vec<u8> {
        self.with_bytes(|data, stride| {
            Ok(if width == 0 || stride == 0 || width * 4 == stride {
                data.to_vec()
            } else {
                data.chunks_exact(stride)
                    .flat_map(|row| row[..width * 4].iter().copied())
                    .collect()
            })
        })
        .unwrap()
    }
}
impl Drop for Pixels {
    fn drop(&mut self) {
        match self {
            Self::Mapped { buffer, pool, .. } => {
                buffer.unmap();
                pool.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push(buffer.clone());
            }
            #[cfg(test)]
            Self::Packed(_) => {}
        }
    }
}
#[derive(Default)]
struct ReadbackOrder {
    next: u64,
    ready: std::collections::BTreeMap<u64, Option<Video>>,
}
impl ReadbackOrder {
    fn complete(
        &mut self,
        sequence: u64,
        video: Option<Video>,
        send: &SyncSender<Video>,
        stats: &Stats,
        pending: &AtomicUsize,
    ) {
        self.ready.insert(sequence, video);
        while let Some(video) = self.ready.remove(&self.next) {
            match video {
                None => {
                    stats.gpu_busy.fetch_add(1, Ordering::Relaxed);
                    stats.missed.fetch_add(1, Ordering::Relaxed);
                }
                Some(video) => {
                    if send.try_send(video).is_err() {
                        stats.queue_dropped.fetch_add(1, Ordering::Relaxed);
                        stats.missed.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
            self.next += 1;
            pending.fetch_sub(1, Ordering::Relaxed);
        }
    }
}
use super::composite::{Input, Mixer};
use crate::{background::Background, layers::Layer, modules::ModulePane};

pub struct Scene<'a> {
    pub master: crate::layers::Master,
    pub panes: &'a mut [ModulePane],
    pub single: Option<usize>,
    pub layers: &'a [usize],
    pub background: Background,
}
impl<'a> Scene<'a> {
    fn single(pane: &'a mut ModulePane) -> Self {
        Self {
            master: Default::default(),
            background: pane.background,
            panes: std::slice::from_mut(pane),
            single: Some(0),
            layers: &[],
        }
    }
}
struct Plane {
    render: Output,
    input: Input,
    settings: Layer,
}
struct Fade {
    input: Input,
    start: std::time::Instant,
    duration: f32,
}

const MAX_PREVIEW_EVENTS: usize = 256;

/// The editor may repaint faster than its offscreen preview, especially when
/// the recorder is skipping saturated GPU submissions. Keep the latest motion
/// between button transitions and preserve press/release order.
fn enqueue_preview_event(events: &mut Vec<egui::Event>, event: egui::Event) {
    use egui::Event::{PointerButton, PointerGone, PointerMoved};
    match (&event, events.last_mut()) {
        (PointerMoved(_), Some(last @ PointerMoved(_))) => {
            *last = event;
            return;
        }
        (PointerGone, Some(PointerGone)) => return,
        _ => {}
    }
    // The same preview can be visible in more than one editor pane. Ignore
    // duplicate edges for a button so every queued gesture stays balanced.
    if let PointerButton {
        button, pressed, ..
    } = &event
        && events.iter().rev().find_map(|queued| match queued {
            PointerButton {
                button: old,
                pressed,
                ..
            } if old == button => Some(pressed),
            _ => None,
        }) == Some(pressed)
    {
        return;
    }
    if events.len() == MAX_PREVIEW_EVENTS {
        if let Some(index) = events
            .iter()
            .position(|queued| !matches!(queued, PointerButton { .. }))
        {
            events.remove(index);
        } else {
            // Under an extreme stall the queue may contain only button edges.
            // Retire one complete queued gesture, retaining releases for any
            // presses already consumed by the preview and any still-held press.
            let mut complete = None;
            for (index, queued) in events.iter().enumerate() {
                if let PointerButton { button, pressed: true, .. } = queued
                    && let Some(offset) = events[index + 1..].iter().position(|next| {
                        matches!(next, PointerButton { button: next_button, pressed: false, .. } if next_button == button)
                    })
                {
                    complete = Some((index, index + 1 + offset));
                    break;
                }
            }
            // There are only five possible buttons. Once duplicate edges have
            // been removed, a full button-only queue always contains a pair.
            if let Some((press, release)) = complete {
                events.remove(release);
                events.remove(press);
            } else {
                return;
            }
        }
    }
    events.push(event);
}

pub struct Output {
    fps: u32,
    target: Option<String>,
    transparent: bool,
    still: Option<(crate::modules::ImageAsset, egui::TextureHandle)>,
    still_rendered: bool,
    native_effects: bool,
    mixer: Option<Mixer>,
    pre_master: Option<(wgpu::TextureView, Input)>,
    planes: Vec<Plane>,
    fade: Option<Fade>,
    state: egui_wgpu::RenderState,
    renderer: egui_wgpu::Renderer,
    ctx: egui::Context,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    pub id: egui::TextureId,
    size: [u32; 2],
    pending: Arc<AtomicUsize>,
    buffers: Arc<Mutex<Vec<wgpu::Buffer>>>,
    events: Vec<egui::Event>,
    modifiers: egui::Modifiers,
    pointer_captured: bool,
    sequence: u64,
    order: Arc<Mutex<ReadbackOrder>>,
}
impl Output {
    pub(crate) fn set_native_effects(&mut self, enabled: bool) {
        if self.native_effects == enabled {
            return;
        }
        self.native_effects = enabled;
        self.ctx
            .data_mut(|data| data.insert_temp(egui::Id::new("full-resolution-shaders"), enabled));
        for plane in &mut self.planes {
            plane.render.set_native_effects(enabled);
        }
    }

    pub fn poll(&self) {
        let _ = self.state.device.poll(wgpu::PollType::Poll);
    }

    pub fn finish_readbacks(&self) {
        // Only used when quitting; normal Stop remains asynchronous in the UI.
        let _ = self.state.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(std::time::Duration::from_millis(200)),
        });
    }
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn new(state: egui_wgpu::RenderState, size: [u32; 2], fps: u32) -> Self {
        let format = wgpu::TextureFormat::Bgra8Unorm;
        let (texture, view) = Self::render_target(&state.device, size);
        let id = state.renderer.write().register_native_texture(
            &state.device,
            &view,
            wgpu::FilterMode::Linear,
        );
        let renderer = egui_wgpu::Renderer::new(&state.device, format, Default::default());
        let ctx = egui::Context::default();
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::new("visual-output-format"), format);
            d.insert_temp(egui::Id::new("recording-output"), true);
            d.insert_temp(egui::Id::new(crate::modules::PRESENTATION), true);
            d.insert_temp(egui::Id::new("visual-target-fps"), fps);
        });
        Self {
            fps,
            target: None,
            transparent: false,
            still: None,
            still_rendered: false,
            native_effects: false,
            mixer: None,
            pre_master: None,
            planes: Vec::new(),
            fade: None,
            state,
            renderer,
            ctx,
            texture,
            view,
            id,
            size,
            pending: Arc::default(),
            buffers: Arc::default(),
            events: Vec::new(),
            modifiers: Default::default(),
            pointer_captured: false,
            sequence: 0,
            order: Arc::default(),
        }
    }
    fn render_target(device: &wgpu::Device, size: [u32; 2]) -> (wgpu::Texture, wgpu::TextureView) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("recording output"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Bgra8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        (texture, view)
    }

    /// Resize the render targets without replacing the egui context, shader
    /// libraries, or stable texture IDs consumed by the editor and output window.
    pub(crate) fn configure(&mut self, size: [u32; 2], fps: u32) {
        if self.fps != fps {
            self.fps = fps;
            self.ctx
                .data_mut(|d| d.insert_temp(egui::Id::new("visual-target-fps"), fps));
        }
        if self.size != size {
            self.size = size;
            self.still_rendered = false;
            (self.texture, self.view) = Self::render_target(&self.state.device, size);
            self.state
                .renderer
                .write()
                .update_egui_texture_from_wgpu_texture(
                    &self.state.device,
                    &self.view,
                    wgpu::FilterMode::Linear,
                    self.id,
                );
            self.pre_master = None;
            // Preview resize is never used on an active recorder. Retire buffers
            // of the previous dimensions if a caller prepared the staging pool.
            self.buffers
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clear();
        }
        for plane in &mut self.planes {
            let resized = plane.render.size != size;
            plane.render.configure(size, fps);
            if resized {
                plane.input = self
                    .mixer
                    .as_ref()
                    .unwrap()
                    .input(&self.state.device, &plane.render.view);
            }
        }
    }

    /// Forward only this preview's gestures, transformed into output pixels.
    /// Events accumulate until the next output frame when recording below UI FPS.
    pub fn preview_input(&mut self, ui: &egui::Ui, rect: egui::Rect) {
        let response = ui.interact(
            rect,
            ui.id().with("recording-camera"),
            egui::Sense::click_and_drag(),
        );
        let hovered = response.contains_pointer();
        let scale = self.size[0] as f32 / rect.width().max(1.0);
        let transform = |p: egui::Pos2| egui::Pos2::ZERO + (p - rect.min) * scale;
        ui.input(|input| {
            if self.modifiers != input.modifiers {
                self.modifiers = input.modifiers;
                enqueue_preview_event(
                    &mut self.events,
                    egui::Event::ModifiersChanged(self.modifiers),
                );
            }
            for event in &input.events {
                let mapped = match event {
                    egui::Event::PointerMoved(pos) if hovered || self.pointer_captured => {
                        Some(egui::Event::PointerMoved(transform(*pos)))
                    }
                    egui::Event::PointerButton {
                        pos,
                        button,
                        pressed,
                        modifiers,
                    } if (hovered && *pressed) || self.pointer_captured => {
                        self.pointer_captured = *pressed;
                        Some(egui::Event::PointerButton {
                            pos: transform(*pos),
                            button: *button,
                            pressed: *pressed,
                            modifiers: *modifiers,
                        })
                    }
                    egui::Event::MouseWheel { .. } | egui::Event::Zoom(_) if hovered => {
                        Some(event.clone())
                    }
                    egui::Event::PointerGone => {
                        self.pointer_captured = false;
                        Some(event.clone())
                    }
                    _ => None,
                };
                if let Some(event) = mapped {
                    enqueue_preview_event(&mut self.events, event);
                }
            }
        });
        if !hovered && !self.pointer_captured {
            enqueue_preview_event(&mut self.events, egui::Event::PointerGone);
        }
    }
    pub fn thumbnail(&self, target: &str) -> Option<egui::TextureId> {
        self.planes
            .iter()
            .find(|p| p.render.target.as_deref() == Some(target))
            .map(|p| p.render.id)
    }
    pub(crate) fn has_pane(&self, target: &str) -> bool {
        (self.target.as_deref() == Some(target) && self.still.is_none())
            || self.planes.iter().any(|plane| {
                plane.settings.visible
                    && plane.settings.opacity > 0.
                    && plane.render.target.as_deref() == Some(target)
                    && plane.render.still.is_none()
            })
    }
    pub fn preview_pane(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        target: &str,
        interactive: bool,
        fill: bool,
    ) -> bool {
        let render = if self.target.as_deref() == Some(target) {
            self
        } else {
            let Some(plane) = self.planes.iter_mut().find(|plane| {
                plane.settings.visible
                    && plane.settings.opacity > 0.
                    && plane.render.target.as_deref() == Some(target)
            }) else {
                return false;
            };
            &mut plane.render
        };
        // A still only replaces the layer feed. Keep the source editable on the dashboard.
        if render.still.is_some() {
            return false;
        }
        let dest = if fill {
            crate::output::fill(rect, render.size)
        } else {
            crate::output::fit(rect, render.size)
        };
        if interactive {
            render.preview_input(ui, dest);
        }
        ui.painter_at(rect).image(
            render.id,
            dest,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            egui::Color32::WHITE,
        );
        true
    }
    fn new_readback(&self) -> wgpu::Buffer {
        let stride = (self.size[0] * 4).div_ceil(256) * 256;
        self.state.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("recording readback"),
            size: u64::from(stride) * u64::from(self.size[1]),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        })
    }
    pub(super) fn prepare_mixer(&mut self) {
        // Reserve staging space before frame zero. Only the recording output
        // needs readback buffers, never previews or individual layers.
        let mut pool = self.buffers.lock().unwrap_or_else(|e| e.into_inner());
        while pool.len() < 3 {
            pool.push(self.new_readback());
        }

        self.mixer
            .get_or_insert_with(|| Mixer::new(&self.state.device));
    }
    /// A clip fade belongs to the instrument. Other layers stay live.
    pub(crate) fn transition_pane(&mut self, id: &str, seconds: f32) {
        if self.target.as_deref() == Some(id) {
            self.transition(seconds);
        } else if let Some(plane) = self
            .planes
            .iter_mut()
            .find(|p| p.render.target.as_deref() == Some(id))
        {
            plane.render.transition(seconds);
        }
    }
    /// Freeze only the last program frame. No second live scene or audio graph.
    pub fn transition(&mut self, seconds: f32) {
        self.fade = None;
        if seconds <= 0. {
            return;
        }
        let device = &self.state.device;
        let previous = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Previous scene"),
            size: self.texture.size(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.texture.format(),
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_texture(
            self.texture.as_image_copy(),
            previous.as_image_copy(),
            previous.size(),
        );
        self.state.queue.submit([encoder.finish()]);
        let mixer = self.mixer.get_or_insert_with(|| Mixer::new(device));
        self.fade = Some(Fade {
            input: mixer.input(device, &previous.create_view(&Default::default())),
            start: std::time::Instant::now(),
            duration: seconds,
        });
    }
    pub fn draw_preview(
        &mut self,
        scene: &mut Scene<'_>,
        frame: &crate::analysis::AnalysisFrame,
        theme: &crate::theme::AppTheme,
        live: bool,
        time: f64,
    ) {
        self.draw_scene(scene, frame, theme, live, time, None, &Arc::default());
    }
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw(
        &mut self,
        pane: &mut ModulePane,
        frame: &crate::analysis::AnalysisFrame,
        theme: &crate::theme::AppTheme,
        live: bool,
        time: f64,
        send: Option<&SyncSender<Video>>,
        stats: &Arc<Stats>,
    ) {
        self.draw_scene(
            &mut Scene::single(pane),
            frame,
            theme,
            live,
            time,
            send,
            stats,
        );
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_scene(
        &mut self,
        scene: &mut Scene<'_>,
        frame: &crate::analysis::AnalysisFrame,
        theme: &crate::theme::AppTheme,
        live: bool,
        time: f64,
        send: Option<&SyncSender<Video>>,
        stats: &Arc<Stats>,
    ) {
        // Backpressure must protect the renderer as well as the readback pool.
        // A frame which cannot enter the encoder queue should not consume GPU
        // time that would delay the three frames already waiting for readback.
        // The preview keeps the last submitted texture during overload.
        if send.is_some() {
            self.poll();
            if self.pending.load(Ordering::Relaxed) >= 3 {
                stats.gpu_busy.fetch_add(1, Ordering::Relaxed);
                stats.missed.fetch_add(1, Ordering::Relaxed);
                return;
            }
        }
        let mut commands = Vec::with_capacity(scene.layers.len() + 1);
        let readback = self.encode_scene(
            scene,
            frame,
            theme,
            live,
            time,
            send.is_some(),
            &mut commands,
        );
        self.state.queue.submit(commands);
        let stride = (self.size[0] * 4).div_ceil(256) * 256;
        if let (Some(buffer), Some(send)) = (readback, send) {
            self.pending.fetch_add(1, Ordering::Relaxed);
            let pending = self.pending.clone();
            let mapped = buffer.clone();
            let send = send.clone();
            let stats = stats.clone();
            let buffers = self.buffers.clone();
            let order = self.order.clone();
            let sequence = self.sequence;
            self.sequence += 1;
            buffer
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |result| {
                    let video = result.ok().map(|_| Video {
                        pixels: Pixels::Mapped {
                            buffer: mapped,
                            stride: stride as usize,
                            pool: buffers,
                        },
                        time,
                    });
                    // Mapping callbacks may arrive in a different order from submissions.
                    // Keep at most three readbacks outstanding and deliver monotonic PTS.
                    order
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .complete(sequence, video, &send, &stats, &pending);
                });
        }
        if send.is_some() {
            self.poll();
        }
    }

    /// Encode every plane into the same submission. Each renderer owns its
    /// uniforms and uploads; only immutable callback libraries are shared.
    #[allow(clippy::too_many_arguments)]
    fn encode_scene(
        &mut self,
        scene: &mut Scene<'_>,
        frame: &crate::analysis::AnalysisFrame,
        theme: &crate::theme::AppTheme,
        live: bool,
        time: f64,
        readback_requested: bool,
        commands: &mut Vec<wgpu::CommandBuffer>,
    ) -> Option<wgpu::Buffer> {
        if self
            .fade
            .as_ref()
            .is_some_and(|f| f.start.elapsed().as_secs_f32() >= f.duration)
        {
            self.fade = None;
        }
        let mut count = 0;
        for &index in scene.layers {
            let pane = &mut scene.panes[index];
            // A project with no Mixer edits exports its implicit default layers.
            let layer = pane.layer.unwrap_or_default();
            // Keep input state and renderer caches attached to a pane when reordering.
            if let Some(offset) = self.planes[count..]
                .iter()
                .position(|p| p.render.target.as_deref() == Some(pane.instance_id()))
            {
                self.planes.swap(count, count + offset);
            } else {
                if !layer.visible || layer.opacity <= 0. {
                    continue;
                }
                let mut render = Self::new(self.state.clone(), self.size, self.fps);
                render.transparent = true;
                render.set_native_effects(self.native_effects);
                let mixer = self
                    .mixer
                    .get_or_insert_with(|| Mixer::new(&self.state.device));
                let input = mixer.input(&self.state.device, &render.view);
                self.planes.insert(
                    count,
                    Plane {
                        render,
                        input,
                        settings: layer,
                    },
                );
            }
            let plane = &mut self.planes[count];
            plane.settings = layer;
            count += 1;
            if !layer.visible || layer.opacity <= 0. {
                continue;
            }
            // All planes submit sequentially to the same BGRA device. Share
            // compiled shader libraries across the output and every layer,
            // while keeping each pane's uniforms, textures and egui IDs local.
            let libraries = &mut self.renderer.callback_resources;
            std::mem::swap(libraries, &mut plane.render.renderer.callback_resources);
            plane.render.encode_scene(
                &mut Scene::single(pane),
                frame,
                theme,
                live,
                time,
                false,
                commands,
            );
            std::mem::swap(libraries, &mut plane.render.renderer.callback_resources);
        }
        self.planes.truncate(count);
        let mut pane = scene.single.map(|i| &mut scene.panes[i]);
        let target = pane.as_ref().map(|p| p.instance_id());
        if self.target.as_deref() != target {
            self.target = target.map(str::to_owned);
            self.still_rendered = false;
            self.events.clear();
            self.pointer_captured = false;
        }
        let rect = egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(self.size[0] as f32, self.size[1] as f32),
        );
        let asset = pane
            .as_deref()
            .filter(|_| self.transparent)
            .and_then(|p| p.layer_image.as_ref());
        match asset {
            None => {
                self.still = None;
                self.still_rendered = false;
            }
            Some(image) if self.still.as_ref().is_none_or(|(old, _)| old != image) => {
                self.still = Some((image.clone(), image.upload(&self.ctx)));
                self.still_rendered = false;
            }
            _ => {}
        }
        // Still-image layers only need new pixels after a source or canvas
        // change. The blend/effect pass remains live for faders and animation.
        if self.still.is_some() && self.still_rendered {
            return None;
        }
        let mut output = self.ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(rect),
                time: Some(time),
                events: std::mem::take(&mut self.events),
                ..Default::default()
            },
            |ui| {
                if let Some((image, texture)) = &self.still {
                    let dest = crate::output::fit(rect, image.size().map(|d| d as u32));
                    crate::output::paint(ui, texture.id(), dest);
                } else if let Some(pane) = pane.as_deref_mut() {
                    ui.data_mut(|d| {
                        d.insert_temp(
                            egui::Id::new(crate::background::PANE_PAINTED),
                            self.transparent,
                        )
                    });
                    pane.draw(ui, rect, frame, theme, live);
                } else {
                    scene.background.paint(ui, rect);
                }
            },
        );
        let jobs = self.ctx.tessellate(output.shapes, 1.0);
        for (id, deltas) in output.textures_delta.set.drain() {
            for delta in deltas {
                self.renderer
                    .update_texture(&self.state.device, &self.state.queue, id, &delta);
            }
        }
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: self.size,
            pixels_per_point: 1.0,
        };
        let mut encoder = self
            .state
            .device
            .create_command_encoder(&Default::default());
        let buffers = self.renderer.update_buffers(
            &self.state.device,
            &self.state.queue,
            &mut encoder,
            &jobs,
            &screen,
        );
        // Render straight to the final texture at unity. Lazily allocate one
        // reusable intermediate only when finishing the mixed frame.
        let master = scene.master;
        let graded = master.enabled();
        let destination = if graded {
            let device = &self.state.device;
            let mixer = self.mixer.get_or_insert_with(|| Mixer::new(device));
            &self
                .pre_master
                .get_or_insert_with(|| {
                    let view = device
                        .create_texture(&wgpu::TextureDescriptor {
                            label: Some("Unprocessed master"),
                            size: self.texture.size(),
                            mip_level_count: 1,
                            sample_count: 1,
                            dimension: wgpu::TextureDimension::D2,
                            format: self.texture.format(),
                            usage: wgpu::TextureUsages::TEXTURE_BINDING
                                | wgpu::TextureUsages::RENDER_ATTACHMENT
                                | wgpu::TextureUsages::COPY_SRC,
                            view_formats: &[],
                        })
                        .create_view(&Default::default());
                    let input = mixer.input(device, &view);
                    (view, input)
                })
                .0
        } else {
            &self.view
        };
        let visible = |plane: &Plane| plane.settings.visible && plane.settings.opacity > 0.;
        if let Some(mixer) = &self.mixer {
            for plane in self.planes.iter_mut().filter(|p| visible(p)) {
                mixer.prepare(
                    &self.state.device,
                    &self.state.queue,
                    &mut encoder,
                    &mut plane.input,
                    plane.settings,
                    time,
                );
            }
        }
        let first_advanced = self
            .planes
            .iter()
            .position(|plane| visible(plane) && plane.settings.blend.advanced())
            .unwrap_or(self.planes.len());
        let advanced = first_advanced < self.planes.len();
        if !advanced && let Some(mixer) = &mut self.mixer {
            mixer.clear_backdrop();
        }
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Scene background and layers"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: destination,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(if self.transparent {
                                wgpu::Color::TRANSPARENT
                            } else {
                                wgpu::Color::BLACK
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            self.renderer.render(&mut pass, &jobs, &screen);
            // Reuse the same tile-memory render pass on Metal. Reset egui's
            // scissor before running the fullscreen compositing pipelines.
            if first_advanced > 0
                && let Some(mixer) = &self.mixer
            {
                pass.set_viewport(0., 0., self.size[0] as f32, self.size[1] as f32, 0., 1.);
                pass.set_scissor_rect(0, 0, self.size[0], self.size[1]);
                for plane in self.planes[..first_advanced]
                    .iter_mut()
                    .filter(|p| visible(p))
                {
                    mixer.blend(
                        &mut pass,
                        &self.state.queue,
                        &mut plane.input,
                        plane.settings,
                        time,
                    );
                }
            }
        }
        if advanced && let Some(mixer) = &mut self.mixer {
            let mut remaining = &mut self.planes[first_advanced..];
            while !remaining.is_empty() {
                let count = remaining
                    .iter()
                    .take_while(|p| !p.settings.blend.advanced() || !visible(p))
                    .count();
                let (ordinary, rest) = remaining.split_at_mut(count);
                if ordinary.iter().any(visible) {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("Blend layers"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: destination,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Load,
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        ..Default::default()
                    });
                    for plane in ordinary.iter_mut().filter(|p| visible(p)) {
                        mixer.blend(
                            &mut pass,
                            &self.state.queue,
                            &mut plane.input,
                            plane.settings,
                            time,
                        );
                    }
                }
                let Some((plane, rest)) = rest.split_first_mut() else {
                    break;
                };
                mixer.blend_advanced(
                    &self.state.device,
                    &self.state.queue,
                    &mut encoder,
                    destination,
                    &mut plane.input,
                    plane.settings,
                    time,
                );
                remaining = rest;
            }
        }
        let master_layer = Layer {
            opacity: master.level,
            fx: master.fx,
            blend: crate::layers::Blend::Normal,
            ..Default::default()
        };
        if graded && let (Some(mixer), Some((_, input))) = (&self.mixer, &mut self.pre_master) {
            mixer.prepare(
                &self.state.device,
                &self.state.queue,
                &mut encoder,
                input,
                master_layer,
                time,
            );
        }
        // Fade from a frozen, already graded frame after processing the incoming scene.
        if (graded || self.fade.is_some())
            && let Some(mixer) = &self.mixer
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Master and transition"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if graded {
                            wgpu::LoadOp::Clear(wgpu::Color::BLACK)
                        } else {
                            wgpu::LoadOp::Load
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if graded && let Some((_, input)) = &mut self.pre_master {
                mixer.blend(&mut pass, &self.state.queue, input, master_layer, time);
            }
            if let Some(fade) = &mut self.fade {
                let t = (fade.start.elapsed().as_secs_f32() / fade.duration).min(1.);
                mixer.crossfade(
                    &mut pass,
                    &self.state.queue,
                    &mut fade.input,
                    1. - t * t * (3. - 2. * t),
                );
            }
        }
        let stride = (self.size[0] * 4).div_ceil(256) * 256;
        // Preparation compiles shaders and allocates textures, but does not
        // enter the readback sequence or race with the first captured frame.
        let readback = if readback_requested {
            // The caller reserves the readback slot before rendering. Only
            // this producer increments pending; mapping callbacks release it.
            debug_assert!(self.pending.load(Ordering::Relaxed) < 3);
            let buffer = self
                .buffers
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .pop()
                .unwrap_or_else(|| self.new_readback());
            encoder.copy_texture_to_buffer(
                self.texture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(stride),
                        rows_per_image: Some(self.size[1]),
                    },
                },
                self.texture.size(),
            );
            Some(buffer)
        } else {
            None
        };
        commands.extend(buffers);
        commands.push(encoder.finish());
        self.still_rendered = self.still.is_some();
        for id in output.textures_delta.free.drain() {
            self.renderer.free_texture(&id);
        }
        readback
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        self.state.renderer.write().free_texture(&self.id);
    }
}

#[cfg(all(test, target_os = "macos"))]
mod performance_test;
#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    #[test]
    #[ignore = "requires native GPU readback"]
    fn clip_crossfade_blends_the_previous_frame_on_the_target_pane() {
        let device = block_on(egui_wgpu::RenderState::create(
            &Default::default(),
            &wgpu::Instance::default(),
            None,
            Default::default(),
        ))
        .unwrap();
        let mut pane = ModulePane::new(crate::modules::ModuleKind::Spectrum);
        pane.background.mode = crate::background::Mode::Color;
        let mut output = Output::new(device.clone(), [320, 180], 60);
        let (send, recv) = std::sync::mpsc::sync_channel(3);
        let draw = |output: &mut Output, pane: &mut ModulePane| {
            output.draw(
                pane,
                &Default::default(),
                &Default::default(),
                true,
                0.,
                Some(&send),
                &Arc::default(),
            );
            device
                .device
                .poll(wgpu::PollType::wait_indefinitely())
                .unwrap();
            recv.recv_timeout(std::time::Duration::from_secs(5))
                .unwrap()
                .pixels
                .packed(320)
        };
        pane.background.start = [255, 0, 0];
        let before = draw(&mut output, &mut pane);
        output.transition_pane("other", 30.);
        assert!(output.fade.is_none());
        output.transition_pane(pane.instance_id(), 30.);
        output.fade.as_mut().unwrap().start -= std::time::Duration::from_secs(15);
        pane.background.start = [0, 0, 255];
        let middle = draw(&mut output, &mut pane);
        output.transition_pane(pane.instance_id(), 0.);
        let after = draw(&mut output, &mut pane);
        let mixed = before
            .iter()
            .zip(&middle)
            .zip(&after)
            .filter(|&((&a, &b), &c)| {
                a.abs_diff(c) > 180 && (a as i32 + c as i32 - 2 * b as i32).abs() < 15
            })
            .count();
        assert!(
            mixed > 320 * 180 / 2,
            "{mixed} color channels near midpoint"
        );
    }
    #[test]
    fn preview_event_queue_coalesces_motion_and_bounds_stalled_gestures() {
        use egui::{Event, PointerButton, pos2};
        let press = |button, pressed| Event::PointerButton {
            pos: pos2(20., 20.),
            button,
            pressed,
            modifiers: Default::default(),
        };
        let mut events = Vec::new();
        enqueue_preview_event(&mut events, press(PointerButton::Primary, true));
        for i in 0..10_000 {
            enqueue_preview_event(&mut events, Event::PointerMoved(pos2(i as f32, 20.)));
        }
        enqueue_preview_event(&mut events, press(PointerButton::Primary, false));
        for _ in 0..10_000 {
            enqueue_preview_event(&mut events, Event::PointerGone);
        }
        assert_eq!(events.len(), 4);
        assert_eq!(events[0], press(PointerButton::Primary, true));
        assert_eq!(events[1], Event::PointerMoved(pos2(9999., 20.)));
        assert_eq!(events[2], press(PointerButton::Primary, false));
        assert_eq!(events[3], Event::PointerGone);
        events.clear();

        // Secondary was pressed in an earlier rendered frame. Never drop its
        // release while retiring complete, still-queued primary gestures.
        enqueue_preview_event(&mut events, press(PointerButton::Secondary, false));
        for _ in 0..10_000 {
            enqueue_preview_event(&mut events, press(PointerButton::Primary, true));
            enqueue_preview_event(&mut events, press(PointerButton::Primary, true));
            enqueue_preview_event(&mut events, press(PointerButton::Primary, false));
        }
        enqueue_preview_event(&mut events, press(PointerButton::Primary, true));
        assert!(events.len() <= MAX_PREVIEW_EVENTS);
        assert_eq!(events[0], press(PointerButton::Secondary, false));
        let mut primary_down = false;
        for event in &events[1..] {
            let Event::PointerButton {
                button: PointerButton::Primary,
                pressed,
                ..
            } = event
            else {
                panic!("unexpected event: {event:?}");
            };
            assert_ne!(primary_down, *pressed);
            primary_down = *pressed;
        }
        assert!(primary_down);
        enqueue_preview_event(&mut events, press(PointerButton::Primary, false));
        for i in 0..10_000 {
            enqueue_preview_event(&mut events, Event::PointerMoved(pos2(i as f32, 20.)));
            enqueue_preview_event(&mut events, Event::PointerGone);
        }
        assert!(events.len() <= MAX_PREVIEW_EVENTS);
        assert_eq!(events[0], press(PointerButton::Secondary, false));
        assert!(matches!(events.last(), Some(Event::PointerGone)));
        let primary_edges = events
            .iter()
            .filter_map(|event| match event {
                Event::PointerButton {
                    button: PointerButton::Primary,
                    pressed,
                    ..
                } => Some(*pressed),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(primary_edges.len() % 2, 0);
        assert!(
            primary_edges
                .as_chunks::<2>()
                .0
                .iter()
                .all(|pair| *pair == [true, false])
        );
    }

    #[test]
    fn readbacks_reorder_without_blocking_and_failed_frames_leave_no_holes() {
        let (send, receive) = std::sync::mpsc::sync_channel(3);
        let stats = Stats::default();
        let pending = AtomicUsize::new(3);
        let mut order = ReadbackOrder::default();
        order.complete(
            2,
            Some(Video {
                pixels: Pixels::Packed(vec![2]),
                time: 2.0,
            }),
            &send,
            &stats,
            &pending,
        );
        assert!(receive.try_recv().is_err());
        order.complete(0, None, &send, &stats, &pending);
        order.complete(
            1,
            Some(Video {
                pixels: Pixels::Packed(vec![1]),
                time: 1.0,
            }),
            &send,
            &stats,
            &pending,
        );
        assert_eq!(receive.try_recv().unwrap().time, 1.0);
        assert_eq!(receive.try_recv().unwrap().time, 2.0);
        assert_eq!(pending.load(Ordering::Relaxed), 0);
        assert_eq!(stats.missed.load(Ordering::Relaxed), 1);
    }
    pub(crate) fn block_on<F: std::future::Future>(future: F) -> F::Output {
        struct Wake(std::thread::Thread);
        impl std::task::Wake for Wake {
            fn wake(self: Arc<Self>) {
                self.0.unpark();
            }
        }
        let waker = std::task::Waker::from(Arc::new(Wake(std::thread::current())));
        let mut cx = std::task::Context::from_waker(&waker);
        let mut future = std::pin::pin!(future);
        loop {
            match future.as_mut().poll(&mut cx) {
                std::task::Poll::Ready(v) => return v,
                std::task::Poll::Pending => {
                    std::thread::park_timeout(std::time::Duration::from_millis(1))
                }
            }
        }
    }
    #[test]
    #[ignore = "requires native GPU readback"]
    fn unknown_visualizer_renders_after_live_install() {
        use crate::{modules::ModulePane, project::Project, visualizer_catalog::contours};
        let example =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/visualizers/tide-lace");
        let root = std::env::temp_dir().join(format!("symphos-contour-gpu-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        // Independent from any installed library and other tests in this process.
        let id = "org.example.gpu-lace";
        let fixture = std::fs::read_to_string(example.join("tide-lace.symphos.json"))
            .unwrap()
            .replace("org.example.tide-lace", id);
        let project = Project::decode(fixture.as_bytes()).unwrap();
        let file = root.join("resaved.json");
        project.save(&file).unwrap();
        let project = Project::open(&file).unwrap();
        let scene = &project.scenes.current().unwrap().state;
        let mut pane = ModulePane::new(scene.panes[0].kind);
        pane.restore(&scene.panes[0]);
        pane.background = scene.background;
        pane.set_scene_macros(scene.macros.as_ref().unwrap());
        let device = block_on(egui_wgpu::RenderState::create(
            &Default::default(),
            &wgpu::Instance::default(),
            None,
            Default::default(),
        ))
        .unwrap();
        let scope = device
            .device
            .push_error_scope(wgpu::ErrorFilter::Validation);
        let mut output = Output::new(device.clone(), [322, 182], 60);
        let (send, recv) = std::sync::mpsc::sync_channel(3);
        for installed in [false, true] {
            if installed {
                let pack = root.join("contour.json");
                std::fs::write(
                    &pack,
                    std::fs::read_to_string(example.join("tide-lace.visualizer.json"))
                        .unwrap()
                        .replace("org.example.tide-lace", id),
                )
                .unwrap();
                contours::install(&pack, &root, Some((id, 1))).unwrap();
            }
            output.draw(
                &mut pane,
                &crate::analysis::test_audio_frame(&[(120., 0.4)]),
                &crate::theme::AppTheme::default(),
                true,
                0.,
                Some(&send),
                &Arc::default(),
            );
            device
                .device
                .poll(wgpu::PollType::wait_indefinitely())
                .unwrap();
            let frame = recv
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap();
            // Inspect the actual canvas pixels, excluding aligned readback
            // row padding, which is not part of the presented image.
            let pixels = frame.pixels.packed(output.size[0] as usize);
            let colors = pixels
                .as_chunks::<4>()
                .0
                .iter()
                .collect::<std::collections::HashSet<_>>();
            if installed {
                assert!(colors.len() > 40, "missing contour geometry")
            } else {
                assert_eq!(colors.len(), 1, "missing pane has audience overlays")
            }
        }
        assert!(block_on(scope.pop()).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    #[ignore = "native GPU and dedicated test process for the Core package profile"]
    fn season_reopens_on_gpu_after_missing_package_save() {
        // Startup availability is fixed for a running show. Use fresh processes,
        // like an actual quit/reopen, rather than mutating global state in tests.
        const ROOT: &str = "SYMPHOS_TEST_SEASON_PROJECT";
        let Some(root) = std::env::var_os(ROOT).map(std::path::PathBuf::from) else {
            let dir =
                std::env::temp_dir().join(format!("symphos-gpu-season-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            for mode in ["missing", "installed"] {
                let status = std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--exact","recording::render::tests::season_reopens_on_gpu_after_missing_package_save","--ignored","--nocapture"])
                    .env(ROOT,&dir).env("SYMPHOS_TEST_SEASON_MODE",mode).status().unwrap();
                assert!(status.success(), "{mode} season render");
            }
            std::fs::remove_dir_all(dir).unwrap();
            return;
        };
        use crate::visualizer_catalog::season;
        let installed = std::env::var("SYMPHOS_TEST_SEASON_MODE").unwrap() == "installed";
        let saved = root.join("performance.json");
        let dir = root.join("packages");
        if installed {
            let file = root
                .join("season.symphos-pack")
                .to_str()
                .unwrap()
                .to_owned();
            for action in ["--export-season", "--install-season"] {
                season::command(&[action.into(), file.clone()], &dir)
                    .unwrap()
                    .unwrap();
            }
        }
        season::initialize(&dir, true);
        let project = if installed {
            crate::project::Project::open(&saved).unwrap()
        } else {
            crate::project::Project::decode(include_bytes!(
                "../../tests/fixtures/undertow-v2.symphos.json"
            ))
            .unwrap()
        };
        let scene = &project.scenes.current().unwrap().state;
        let kind = scene.panes[0].kind;
        assert_eq!(season::available(kind), installed);
        let mut pane = crate::modules::ModulePane::new(kind);
        if installed {
            assert!(
                (crate::macros::get(&pane.copy_settings(), "flow").unwrap() - 0.82).abs() < 1e-6
            );
        }
        pane.restore(&scene.panes[0]);
        pane.background = scene.background;
        pane.set_scene_macros(scene.macros.as_ref().unwrap());
        assert!((crate::macros::get(&pane.copy_settings(), "flow").unwrap() - 0.25).abs() < 1e-6);
        let state = block_on(egui_wgpu::RenderState::create(
            &Default::default(),
            &wgpu::Instance::default(),
            None,
            Default::default(),
        ))
        .unwrap();
        let scope = state.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut output = Output::new(state.clone(), [322, 182], 60);
        let (send, recv) = std::sync::mpsc::sync_channel(3);
        output.draw(
            &mut pane,
            &crate::analysis::test_audio_frame(&[(100., 0.25)]),
            &crate::theme::AppTheme::default(),
            true,
            0.,
            Some(&send),
            &Arc::default(),
        );
        state
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let frame = recv
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        let pixels = frame.pixels.packed(output.size[0] as usize);
        let colors = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .collect::<std::collections::HashSet<_>>();
        if installed {
            assert!(colors.len() > 40, "blank installed shader");
        } else {
            assert_eq!(colors.len(), 1, "missing renderer leaked into output");
            project.save(&saved).unwrap();
        }
        assert!(block_on(scope.pop()).is_none());
    }
    #[test]
    #[ignore = "requires GPU readback"]
    fn aurelia_surface_readback() {
        surface_readback(
            crate::modules::ModuleKind::Aurelia,
            [(7, 960, 720), (1, 720, 920), (12, 1280, 720)],
        );
    }
    #[test]
    #[ignore = "requires GPU readback"]
    fn floraison_surface_readback() {
        surface_readback(
            crate::modules::ModuleKind::Floraison,
            [(5, 960, 1080), (1, 720, 920), (8, 1280, 720)],
        );
    }
    #[test]
    #[ignore = "requires GPU readback"]
    fn plume_surface_readback() {
        surface_readback(
            crate::modules::ModuleKind::Plume,
            [(64, 960, 1200), (32, 720, 920), (96, 1280, 720)],
        );
    }
    #[test]
    #[ignore = "requires GPU readback"]
    fn caldera_surface_readback() {
        surface_readback(
            crate::modules::ModuleKind::Caldera,
            [(7, 820, 1260), (3, 720, 720), (12, 1280, 720)],
        );
    }
    #[test]
    #[ignore = "requires GPU readback"]
    fn cymatics2_surface_readback() {
        surface_readback(
            crate::modules::ModuleKind::Cymatics2,
            [
                (0, 960, 960),
                (1, 740, 900),
                (2, 1024, 720),
                (3, 960, 960),
                (4, 3840, 2160),
                (5, 960, 960),
            ],
        );
    }
    #[test]
    #[ignore = "requires GPU readback"]
    fn strata_surface_readback() {
        surface_readback(
            crate::modules::ModuleKind::Strata,
            [(1, 960, 960), (0, 1280, 720), (2, 820, 1060), (3, 960, 960)],
        );
    }
    #[test]
    #[ignore = "requires GPU readback"]
    fn veroni_surface_readback() {
        surface_readback(
            crate::modules::ModuleKind::Veroni,
            [(106, 960, 960), (48, 820, 1060), (240, 1280, 720)],
        );
    }
    #[test]
    #[ignore = "requires GPU readback"]
    fn classic_rings_surface_readback() {
        surface_readback(crate::modules::ModuleKind::Rings, [(6, 960, 960)]);
    }
    #[test]
    #[ignore = "requires GPU readback"]
    fn rings2_surface_readback() {
        surface_readback(
            crate::modules::ModuleKind::Rings2,
            [(9, 960, 960), (4, 720, 960), (12, 1280, 720)],
        );
    }
    #[test]
    #[ignore = "requires GPU readback"]
    fn tunnel_surface_readback() {
        surface_readback(
            crate::modules::ModuleKind::Tunnel,
            [(0, 960, 960), (1, 1280, 720), (2, 720, 960), (3, 960, 960)],
        );
    }
    #[test]
    #[ignore = "requires GPU readback"]
    fn hologram_surface_readback() {
        surface_readback(
            crate::modules::ModuleKind::Hologram,
            [(9, 960, 960), (10, 960, 960), (0, 1280, 720), (5, 720, 960)],
        );
    }
    #[test]
    #[ignore = "requires Metal for visual review"]
    fn lotus_surface_readback() {
        surface_readback(
            crate::modules::ModuleKind::Resonance,
            [(0, 960, 960), (1, 1280, 720), (2, 720, 960)],
        );
    }
    #[test]
    #[ignore = "requires Metal for visual review"]
    fn ripple_surface_readback() {
        for kind in [
            crate::modules::ModuleKind::Sphere,
            crate::modules::ModuleKind::Cylinder,
        ] {
            surface_readback(kind, [(0, 768, 768)]);
        }
    }

    fn surface_readback<const N: usize>(
        kind: crate::modules::ModuleKind,
        cases: [(usize, u32, u32); N],
    ) {
        use crate::modules::{ModulePane, ModuleSettings};
        let instance = wgpu::Instance::default();
        let state = block_on(egui_wgpu::RenderState::create(
            &Default::default(),
            &instance,
            None,
            Default::default(),
        ))
        .unwrap();
        let scope = state.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let theme = crate::theme::AppTheme::default();
        let stats = Arc::new(Stats::default());
        let (send, receive) = std::sync::mpsc::sync_channel(3);
        let name = kind.label().to_lowercase().replace(' ', "");
        let env = format!("SYMPHOS_{}", name.to_uppercase());
        let dir = std::env::var_os(format!("{env}_PREVIEWS"));
        let quiet = crate::analysis::test_audio_frame(&[]);
        for (count, width, height) in cases {
            let mut output = Output::new(state.clone(), [width, height], 60);
            let mut pane = ModulePane::new_with_palette(kind, crate::colors::Palette::Theme);
            let mut settings = pane.copy_settings();
            match &mut settings {
                ModuleSettings::Sphere(s) | ModuleSettings::Cylinder(s) => s.preview_ripples(false),
                ModuleSettings::Aurelia(s) => s.count = count,
                ModuleSettings::Floraison(s) => s.stems = count,
                ModuleSettings::Cymatics2(s) => s.apply_look(count),
                ModuleSettings::Resonance(s) => s.apply_look(count),
                ModuleSettings::Strata(s) => s.form = count,
                ModuleSettings::Rings(s) | ModuleSettings::Rings2(s) => s.rings = count,
                ModuleSettings::Tunnel(s) => {
                    s.form = count;
                    s.tunnel_motion.axial = count > 1;
                }
                ModuleSettings::Hologram(s) => {
                    s.form = count;
                    if count < 9 {
                        s.sections.view = 3;
                    }
                }
                ModuleSettings::Veroni(s) => s.cells = count as u32,
                ModuleSettings::Caldera(s) => s.facets = count,
                ModuleSettings::Plume(s) => s.lanes = count,
                _ => unreachable!(),
            }
            pane.apply_macro_settings(&settings);
            let mut before = None;
            let mut resting_light = 0;
            // Optional silent render for visual review. Animate the synthetic
            // analyzer input, keeping both projections on the same time base.
            let mut movie = std::env::var_os(format!("{env}_RAW"))
                .filter(|_| count == cases[0].0)
                .map(|path| std::fs::File::create(path).unwrap());
            let end = if movie.is_some() { 600 } else { 63 };
            let start = std::time::Instant::now();
            for tick in 0..=end {
                let t = tick as f32 / 60.;
                let pulse = (-6. * (t * 1.7).fract()).exp();
                let mut audio = if tick == 0 {
                    quiet.clone()
                } else {
                    crate::analysis::test_audio_frame(&[
                        (75., 0.25 * pulse),
                        (220. * (1. + t.sin() * 0.5), 0.056),
                        (510. * (2. - (t * 3.).sin()), 0.078),
                        (2300. * (1. + 0.8 * (t * 1.8).sin()), 0.04),
                        (8900., 0.05 * pulse),
                    ])
                };
                audio.sequence = tick + 1;
                if matches!(
                    settings,
                    ModuleSettings::Sphere(_) | ModuleSettings::Cylinder(_)
                ) && tick % 2 == 0
                {
                    pane.ingest(&[Arc::new(crate::capture_history::SpectralFrame {
                        sequence: audio.sequence,
                        time: start + std::time::Duration::from_secs_f64(tick as f64 / 60.),
                        sample_rate: audio.sample_rate,
                        fft_size: audio.fft_size,
                        magnitudes: audio.bins.iter().map(|bin| bin.magnitude).collect(),
                    })]);
                }
                if tick == end - 1 {
                    pane.toggle_freeze(&audio, std::time::Instant::now());
                }
                match &mut settings {
                    ModuleSettings::Sphere(s) | ModuleSettings::Cylinder(s) if tick == end => {
                        s.preview_ripples(true);
                        pane.apply_macro_settings(&settings);
                    }
                    ModuleSettings::Aurelia(s)
                        if tick == end || (movie.is_some() && tick == 300) =>
                    {
                        s.spectrogram = !s.spectrogram;
                        pane.apply_macro_settings(&settings);
                    }
                    ModuleSettings::Rings(_) if tick == end => {
                        pane.apply_palette(crate::colors::Palette::TidalGlass);
                    }
                    ModuleSettings::Rings2(s) if tick == end => {
                        s.band_focus = 0.;
                        s.ribbon = 0.;
                        pane.apply_macro_settings(&settings);
                    }
                    ModuleSettings::Tunnel(s) if tick == end || movie.is_some() && tick == 300 => {
                        s.form = (s.form + 3) % 4;
                        // A frozen placement edit should reuse the captured wave history.
                        if tick != end {
                            s.tunnel_motion.axial = !s.tunnel_motion.axial;
                        }
                        pane.apply_macro_settings(&settings);
                    }
                    ModuleSettings::Hologram(s)
                        if tick == end || movie.is_some() && tick == 300 =>
                    {
                        s.form = if s.form == 9 { 10 } else { 9 };
                        pane.apply_macro_settings(&settings);
                    }
                    ModuleSettings::Resonance(s)
                        if tick == end || (movie.is_some() && matches!(tick, 200 | 400)) =>
                    {
                        s.apply_look(if tick == end {
                            (count + 1) % 3
                        } else {
                            tick as usize / 200
                        });
                        pane.apply_macro_settings(&settings);
                    }
                    ModuleSettings::Cymatics2(s)
                        if tick == end || (movie.is_some() && tick > 0 && tick % 200 == 0) =>
                    {
                        s.apply_look(if tick == end {
                            (count + 1) % 6
                        } else if tick == 200 {
                            3
                        } else {
                            5
                        });
                        pane.apply_macro_settings(&settings);
                    }
                    ModuleSettings::Strata(s)
                        if tick == end || (movie.is_some() && tick > 0 && tick % 200 == 0) =>
                    {
                        s.form = (s.form + 1) % 4;
                        pane.apply_macro_settings(&settings);
                    }
                    ModuleSettings::Veroni(_) if tick == end => {
                        pane.apply_palette(crate::colors::Palette::CoralReef);
                    }
                    ModuleSettings::Caldera(s) if tick == end => {
                        s.spectrogram = false;
                        s.throat = 0.48;
                        s.elevation = 0.91;
                        pane.apply_macro_settings(&settings);
                    }
                    ModuleSettings::Plume(s) if tick == end => {
                        s.width = 0.48;
                        s.aperture = 0.;
                        pane.apply_macro_settings(&settings);
                    }
                    ModuleSettings::Floraison(s) if tick == end || movie.is_some() => {
                        s.bloom = if tick == end {
                            0.
                        } else {
                            0.8 - 0.72 * (-(t - 4.).powi(2) * 1.1).exp()
                        };
                        s.yaw = t * 0.24;
                        pane.apply_macro_settings(&settings);
                    }
                    _ => {}
                }
                let save = tick == 0 || tick >= end - 1;
                output.draw(
                    &mut pane,
                    &audio,
                    &theme,
                    true,
                    t as f64,
                    (save || movie.is_some()).then_some(&send),
                    &stats,
                );
                state
                    .device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .unwrap();
                if save || movie.is_some() {
                    let video = receive
                        .recv_timeout(std::time::Duration::from_secs(5))
                        .unwrap();
                    let mut bytes = video.pixels.packed(width as usize);
                    if let Some(file) = &mut movie
                        && tick < end
                    {
                        use std::io::Write;
                        file.write_all(&bytes).unwrap();
                    }
                    if save {
                        // Wire layers and individual sites cover little of a silent frame.
                        // Check for both bright details and broad coverage of dimmer lines.
                        let sparse = matches!(
                            kind,
                            crate::modules::ModuleKind::Veroni
                                | crate::modules::ModuleKind::Strata
                                | crate::modules::ModuleKind::Rings
                                | crate::modules::ModuleKind::Rings2
                        );
                        let mut lit = 0;
                        let mut highlights = 0;
                        for pixel in bytes.as_chunks_mut::<4>().0 {
                            pixel.swap(0, 2);
                            let peak = pixel[0].max(pixel[1]).max(pixel[2]);
                            lit += u32::from(peak > if sparse { 32 } else { 100 });
                            highlights += u32::from(peak > 100);
                        }
                        // Classic Rings dims its thin traces in silence. Check
                        // for the resting outline, then for live highlights.
                        let visible = if kind == crate::modules::ModuleKind::Rings {
                            lit > width * height / 250
                                && if tick == 0 {
                                    highlights == 0
                                } else {
                                    highlights > 100
                                }
                        } else {
                            lit > width * height / 100 && highlights > 100
                        };
                        assert!(
                            visible,
                            "{name} {count} frame {tick}: {lit} lit pixels, {highlights} highlights"
                        );
                        if kind == crate::modules::ModuleKind::Caldera && tick < end {
                            let light: u64 = bytes
                                .as_chunks::<4>()
                                .0
                                .iter()
                                .map(|p| u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2]))
                                .sum();
                            if tick == 0 {
                                resting_light = light;
                            } else {
                                assert!(
                                    light > resting_light * 5 / 4,
                                    "Caldera {count} needs visible contrast between silence ({resting_light}) and sound ({light})"
                                );
                            }
                        }
                        if let Some(dir) = &dir {
                            std::fs::create_dir_all(dir).unwrap();
                            image::save_buffer(
                                std::path::Path::new(dir)
                                    .join(format!("{name}-{count}-{tick}.png")),
                                &bytes,
                                width,
                                height,
                                image::ColorType::Rgba8,
                            )
                            .unwrap();
                        }
                        if tick == end - 1 {
                            before = Some(bytes);
                        } else if tick == end {
                            let changed = bytes
                                .iter()
                                .zip(before.as_ref().unwrap())
                                .filter(|(x, y)| x.abs_diff(**y) > 8)
                                .count();
                            assert!(
                                changed > (width * height) as usize / 100,
                                "surface didn't change"
                            );
                        }
                    }
                }
                if tick < end - 1 {
                    let deadline =
                        start + std::time::Duration::from_secs_f64((tick + 1) as f64 / 60.);
                    std::thread::sleep(
                        deadline.saturating_duration_since(std::time::Instant::now()),
                    );
                }
            }
        }
        assert_eq!(block_on(scope.pop()).map(|e| e.to_string()), None);
    }
    #[test]
    #[ignore = "requires a compute GPU and synchronous readback"]
    fn magno_render_and_quality() {
        use crate::modules::{ModuleKind, ModulePane, ModuleSettings};
        let instance = wgpu::Instance::default();
        let state = block_on(egui_wgpu::RenderState::create(
            &Default::default(),
            &instance,
            None,
            Default::default(),
        ))
        .unwrap();
        let scope = state.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let theme = crate::theme::AppTheme::default();
        let mut audio = crate::analysis::test_audio_frame(&[
            (72., 0.22),
            (220., 0.09),
            (850., 0.08),
            (2800., 0.04),
            (6800., 0.018),
        ]);
        let quiet = crate::analysis::AnalysisFrame::default();
        let dir = std::env::var_os("SYMPHOS_MAGNO_PREVIEWS");
        let [width, height] = [1280, 720];
        let mut output = Output::new(state.clone(), [width, height], 60);
        let stats = Arc::new(Stats::default());
        let (send, receive) = std::sync::mpsc::sync_channel(3);
        for (form, quality) in [(0, 1), (1, 0), (2, 2), (0, 3)] {
            let mut pane = ModulePane::new(ModuleKind::Magno2);
            let mut settings = pane.copy_settings();
            let ModuleSettings::Magno2(s) = &mut settings else {
                unreachable!()
            };
            s.form = form;
            s.quality = quality;
            pane.apply_macro_settings(&settings);
            let mut times = Vec::new();
            let mut quiet_sum = 0;
            let mut preview = std::env::var_os("SYMPHOS_MAGNO_RAW")
                .filter(|_| quality == 1)
                .map(|path| std::fs::File::create(path).unwrap());
            let mut signal = audio.clone();
            for tick in 0..if preview.is_some() { 420 } else { 90 } {
                let start = std::time::Instant::now();
                audio.sequence = tick + 1;
                if tick >= 90 {
                    // A silent frequency sweep through the five detectors.
                    signal.sequence = tick + 1;
                    let n = (tick - 90) / 22;
                    let age = ((tick - 90) % 22) as f32;
                    let hz = [72., 850., 220., 2800., 6800.][n as usize % 5];
                    for (bin, base) in Arc::make_mut(&mut signal.bins)
                        .iter_mut()
                        .zip(audio.bins.iter())
                    {
                        let gain = if (bin.frequency_hz - hz).abs() < 25. {
                            1.5 * (-age / 8.).exp()
                        } else {
                            0.21
                        };
                        bin.magnitude = base.magnitude * gain;
                        bin.dbfs = base.dbfs + 20. * gain.log10();
                    }
                }
                output.draw(
                    &mut pane,
                    if tick < 32 {
                        &quiet
                    } else if tick < 90 {
                        &audio
                    } else {
                        &signal
                    },
                    &theme,
                    true,
                    tick as f64 / 60.,
                    Some(&send),
                    &stats,
                );
                state
                    .device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .unwrap();
                let video = receive
                    .recv_timeout(std::time::Duration::from_secs(5))
                    .unwrap();
                if tick > 8 {
                    times.push(start.elapsed().as_secs_f64() * 1000.);
                }
                if let Some(file) = &mut preview {
                    use std::io::Write;
                    file.write_all(&video.pixels.packed(width as usize))
                        .unwrap();
                }
                if matches!(tick, 31 | 35 | 54 | 89 | 175 | 302 | 415) {
                    let mut bytes = video.pixels.packed(width as usize);
                    let mut sum = 0u64;
                    for pixel in bytes.as_chunks_mut::<4>().0 {
                        pixel.swap(0, 2);
                        sum += pixel[..3].iter().map(|&v| u64::from(v)).sum::<u64>();
                    }
                    if tick == 31 {
                        quiet_sum = sum;
                    }
                    if tick == 35 {
                        assert!(sum > quiet_sum, "no response to an onset");
                    }
                    if let Some(dir) = &dir {
                        std::fs::create_dir_all(dir).unwrap();
                        image::save_buffer(
                            std::path::Path::new(dir).join(format!("magno-{quality}-{tick}.png")),
                            &bytes,
                            width,
                            height,
                            image::ColorType::Rgba8,
                        )
                        .unwrap();
                    }
                }
                if let Some(wait) =
                    std::time::Duration::from_secs_f64(1. / 60.).checked_sub(start.elapsed())
                {
                    std::thread::sleep(wait);
                }
            }
            times.sort_by(f64::total_cmp);
            eprintln!(
                "Magno 2 tier {quality} with readback median {:.2} ms, p95 {:.2} ms",
                times[times.len() / 2],
                times[times.len() * 95 / 100]
            );
        }
        assert_eq!(block_on(scope.pop()).map(|e| e.to_string()), None);
    }
    #[test]
    #[ignore = "native GPU art/response/quality verification"]
    fn imagined_worlds_and_cymatics_contact_sheets() {
        use crate::modules::{ModuleKind, ModulePane, ModuleSettings};
        let instance = wgpu::Instance::default();
        let state = block_on(egui_wgpu::RenderState::create(
            &Default::default(),
            &instance,
            None,
            Default::default(),
        ))
        .unwrap();
        let scope = state.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut audio = crate::analysis::test_audio_frame(&[
            (85., 0.2),
            (240., 0.18),
            (900., 0.14),
            (3200., 0.08),
        ]);
        let theme = crate::theme::AppTheme::default();
        for kind in [
            ModuleKind::Cathedral,
            ModuleKind::Asterion,
            ModuleKind::Undertow,
            ModuleKind::Tunnel,
            ModuleKind::Hologram,
            ModuleKind::Cymatics,
        ] {
            let count = match kind {
                ModuleKind::Cymatics => 5,
                ModuleKind::Tunnel => 8,
                ModuleKind::Hologram => 12,
                _ => 3,
            };
            let mut hashes = std::collections::HashSet::new();
            for form in 0..count {
                let mut pane = ModulePane::new(kind);
                let mut settings = pane.copy_settings();
                if let ModuleSettings::Cymatics(s) = &mut settings {
                    s.apply_look(form);
                } else {
                    let sculpture = match &mut settings {
                        ModuleSettings::Cathedral(s)
                        | ModuleSettings::Asterion(s)
                        | ModuleSettings::Undertow(s)
                        | ModuleSettings::Tunnel(s)
                        | ModuleSettings::Hologram(s) => s,
                        _ => unreachable!("sculpture in this contact sheet"),
                    };
                    if kind == ModuleKind::Tunnel {
                        sculpture.form = form % 4;
                        sculpture.tunnel_motion.axial = form >= 4;
                    } else if kind == ModuleKind::Hologram && form >= 9 {
                        sculpture.sections.view = form - 8;
                    } else {
                        sculpture.form = form;
                    }
                    sculpture.auto_orbit = false;
                }
                pane.apply_macro_settings(&settings);
                let mut output = Output::new(state.clone(), [640, 360], 60);
                let (send, receive) = std::sync::mpsc::sync_channel(3);
                let stats = Arc::new(Stats::default());
                let frames = if kind == ModuleKind::Tunnel && form >= 4 {
                    96
                } else if kind == ModuleKind::Cymatics {
                    150
                } else {
                    24
                };
                let mut timings = Vec::new();
                let mut initial = Vec::new();
                for tick in 0..frames {
                    if kind == ModuleKind::Tunnel {
                        audio.sequence = tick + 1;
                    }
                    let began = std::time::Instant::now();
                    output.draw(
                        &mut pane,
                        &audio,
                        &theme,
                        kind != ModuleKind::Undertow
                            && (kind != ModuleKind::Tunnel || tick % 32 < 12),
                        tick as f64 / 60.,
                        Some(&send),
                        &stats,
                    );
                    state
                        .device
                        .poll(wgpu::PollType::wait_indefinitely())
                        .unwrap();
                    let video = receive
                        .recv_timeout(std::time::Duration::from_secs(10))
                        .unwrap();
                    if tick > 10 {
                        timings.push(began.elapsed().as_secs_f64() * 1000.);
                    }
                    let mut bytes = video.pixels.packed(640);
                    // Isolate the internal current from camera motion and audio.
                    if matches!(
                        kind,
                        ModuleKind::Undertow | ModuleKind::Tunnel | ModuleKind::Hologram
                    ) {
                        if tick == 0 {
                            initial = bytes.clone();
                        } else if tick + 1 == frames {
                            let changed = initial
                                .as_chunks::<4>()
                                .0
                                .iter()
                                .zip(bytes.as_chunks::<4>().0)
                                .filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 16))
                                .count();
                            assert!(
                                changed > 640 * 360 / 100,
                                "stationary {kind:?} form {form}: {changed} pixels moved"
                            );
                        }
                    }
                    if tick + 1 == frames {
                        for pixel in bytes.as_chunks_mut::<4>().0 {
                            pixel.swap(0, 2);
                        }
                        let colors = bytes
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .map(|p| [p[0], p[1], p[2]])
                            .collect::<std::collections::HashSet<_>>();
                        assert!(colors.len() > 40, "{} form {form} is blank", kind.label());
                        let hash = bytes
                            .iter()
                            .fold(0u64, |h, b| h.wrapping_mul(31).wrapping_add(*b as u64));
                        hashes.insert(hash);
                        if let Some(dir) = std::env::var_os("SYMPHOS_IMAGINED_PREVIEWS") {
                            std::fs::create_dir_all(&dir).unwrap();
                            image::save_buffer(
                                std::path::Path::new(&dir)
                                    .join(format!("{}-{form}.png", kind.label())),
                                &bytes,
                                640,
                                360,
                                image::ColorType::Rgba8,
                            )
                            .unwrap();
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_millis(16));
                }
                timings.sort_by(f64::total_cmp);
                eprintln!(
                    "{} form {form}: median {:.2}, p95 {:.2} ms (640×360 + readback)",
                    kind.label(),
                    timings[timings.len() / 2],
                    timings[timings.len() * 95 / 100]
                );
            }
            assert_eq!(hashes.len(), count, "{} forms are distinct", kind.label());
        }
        assert!(block_on(scope.pop()).is_none());
    }
    #[test]
    #[ignore = "requires GPU; renders factory scene previews and measures steady frames"]
    fn factory_scene_output_previews() {
        let instance = wgpu::Instance::default();
        let state = block_on(egui_wgpu::RenderState::create(
            &Default::default(),
            &instance,
            None,
            Default::default(),
        ))
        .unwrap();
        let scope = state.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let frame = crate::analysis::test_audio_frame(&[
            (60.0, 0.15),
            (120.0, 0.2),
            (440.0, 0.15),
            (2400.0, 0.08),
        ]);
        let theme = crate::theme::AppTheme::default();
        for (i, pack) in crate::scenes::packs::all().iter().enumerate() {
            let mut pane = crate::modules::ModulePane::new(pack.state.panes[0].kind);
            pane.restore(&pack.state.panes[0]);
            pane.background = pack.state.background;
            pane.set_scene_macros(pack.state.macros.as_ref().unwrap());
            // Feed measured, timestamped FFT history as the normal capture lane does.
            // Reusing one analysis sequence alone would leave spectral scenes empty.
            let mut history = crate::capture_history::CaptureHistory::default();
            history.reset(frame.capture_epoch);
            let began = std::time::Instant::now() - std::time::Duration::from_secs(4);
            for tick in 0..120 {
                let mut row = frame.clone();
                row.sequence = tick + 1;
                history.push(
                    &row,
                    began + std::time::Duration::from_secs_f64(tick as f64 / 30.0),
                );
            }
            pane.ingest_input(&history.since(0), &frame);
            let size = [640, 360];
            let mut output = Output::new(state.clone(), size, 60);
            let stats = Arc::new(Stats::default());
            let (send, receive) = std::sync::mpsc::sync_channel(3);
            let mut timings = Vec::new();
            for tick in 0..90 {
                let started = std::time::Instant::now();
                output.draw(
                    &mut pane,
                    &frame,
                    &theme,
                    true,
                    tick as f64 / 60.0,
                    Some(&send),
                    &stats,
                );
                state
                    .device
                    .poll(wgpu::PollType::Wait {
                        submission_index: None,
                        timeout: Some(std::time::Duration::from_secs(10)),
                    })
                    .unwrap();
                let video = receive
                    .recv_timeout(std::time::Duration::from_secs(10))
                    .unwrap();
                let mut bytes = video.pixels.packed(640);
                assert_eq!(bytes.len(), 640 * 360 * 4);
                if tick >= 30 {
                    timings.push(started.elapsed().as_secs_f64() * 1000.0);
                }
                std::thread::sleep(std::time::Duration::from_millis(16));
                if tick == 89 {
                    for pixel in bytes.as_chunks_mut::<4>().0 {
                        pixel.swap(0, 2);
                    }
                    let distinct = bytes
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|p| [p[0], p[1], p[2]])
                        .collect::<std::collections::HashSet<_>>();
                    assert!(distinct.len() > 40, "{} rendered too few colors", pack.name);
                    if let Some(dir) = std::env::var_os("SYMPHOS_PACK_PREVIEWS") {
                        std::fs::create_dir_all(&dir).unwrap();
                        image::save_buffer(
                            std::path::Path::new(&dir).join(format!("scene-{i}.png")),
                            &bytes,
                            640,
                            360,
                            image::ColorType::Rgba8,
                        )
                        .unwrap();
                    }
                }
            }
            timings.sort_by(f64::total_cmp);
            eprintln!(
                "{} · 640×360 output/readback: median {:.2} ms, p95 {:.2} ms, worst {:.2} ms",
                pack.name, timings[30], timings[57], timings[59]
            );
            assert_eq!(stats.missed.load(Ordering::Relaxed), 0);
        }
        assert!(block_on(scope.pop()).is_none());
    }
    #[test]
    #[ignore = "requires a GPU; exercises the live recording scheduler"]
    fn live_scheduler_keeps_timestamps_on_grid_despite_jitter_and_hitches() {
        use super::super::{Recorder, Session};
        use std::{
            sync::atomic::{AtomicBool, AtomicU64},
            time::{Duration, Instant},
        };
        let instance = wgpu::Instance::default();
        let state = block_on(egui_wgpu::RenderState::create(
            &Default::default(),
            &instance,
            None,
            Default::default(),
        ))
        .unwrap();
        let frame = crate::analysis::test_audio_frame(&[(220.0, 0.2)]);
        let theme = crate::theme::AppTheme::default();
        for fps in [60, 120] {
            let mut pane = crate::modules::ModulePane::new(crate::modules::ModuleKind::Waveform);
            let (send, receive) = std::sync::mpsc::sync_channel(3);
            let (ready_send, ready) = std::sync::mpsc::channel();
            ready_send.send(()).unwrap();
            let (audio_send, _audio) = std::sync::mpsc::sync_channel(3);
            let (_result, result) = std::sync::mpsc::channel();
            let mut session = Session {
                ready,
                armed: false,
                audio_send,
                started: Instant::now(),
                running: Arc::new(AtomicBool::new(true)),
                send,
                result,
                stats: Arc::new(Stats::default()),
                output: Output::new(state.clone(), [64, 64], fps),
                next_frame: 0,
                last_ui_frame: None,
                stopping: false,
                stop_time: Arc::new(AtomicU64::new(0)),
                worker: None,
            };
            for (ui_frame, tick) in [0_u64, 1, 4].into_iter().enumerate() {
                // Wake up a quarter frame late, then skip two whole frames.
                session.started =
                    Instant::now() - Duration::from_secs_f64((tick as f64 + 0.25) / fps as f64);
                Recorder::render_session(
                    &mut session,
                    fps,
                    ui_frame as u64,
                    &mut super::Scene::single(&mut pane),
                    &frame,
                    &theme,
                    true,
                );
                // Hidden-pane fallback must not render a second time in this UI frame.
                Recorder::render_session(
                    &mut session,
                    fps,
                    ui_frame as u64,
                    &mut super::Scene::single(&mut pane),
                    &frame,
                    &theme,
                    true,
                );
                state
                    .device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .unwrap();
                let captured = receive.recv_timeout(Duration::from_secs(2)).unwrap();
                assert_eq!(captured.time, tick as f64 / fps as f64);
                assert!(receive.try_recv().is_err());
            }
            assert_eq!(session.stats.missed.load(Ordering::Relaxed), 2);
            assert_eq!(session.output.sequence, 3);
            super::super::audio::install(None);
        }
    }
    #[test]
    #[cfg(target_os = "macos")]
    #[ignore = "requires GPU and native hardware movie encoder"]
    fn output_to_movie_preserves_audio_and_60_or_120_fps_timestamps() {
        let instance = wgpu::Instance::default();
        let state = block_on(egui_wgpu::RenderState::create(
            &Default::default(),
            &instance,
            None,
            Default::default(),
        ))
        .unwrap();
        let frame = crate::analysis::test_audio_frame(&[(220.0, 0.2), (880.0, 0.15)]);
        for (fps, kind, size) in [
            (60, crate::modules::ModuleKind::Cymatics, [1080, 1920]),
            (120, crate::modules::ModuleKind::Waveform, [1280, 720]),
        ] {
            let path = std::env::temp_dir()
                .join(format!("symphos-pipeline-{fps}-{}.mov", std::process::id()));
            let mut pane = crate::modules::ModulePane::new(kind);
            let mut output = Output::new(state.clone(), size, fps);
            let (send, receive) = std::sync::mpsc::sync_channel(3);
            let (audio_send, audio_receive) = std::sync::mpsc::sync_channel(128);
            let stats = Arc::new(Stats::default());
            // Exclude one-time shader compilation from a performance capture.
            output.draw(
                &mut pane,
                &frame,
                &crate::theme::AppTheme::default(),
                true,
                0.0,
                Some(&send),
                &stats,
            );
            state
                .device
                .poll(wgpu::PollType::wait_indefinitely())
                .unwrap();
            receive.recv().unwrap();
            let counters = stats.clone();
            let running = Arc::new(std::sync::atomic::AtomicBool::new(true));
            let run = running.clone();
            let stopped = Arc::new(std::sync::atomic::AtomicU64::new(1_000_000));
            let (ready_send, ready) = std::sync::mpsc::channel();
            let started = std::time::Instant::now();
            let worker = std::thread::spawn(move || {
                super::super::encode_performance(
                    path,
                    size,
                    fps,
                    48000,
                    Default::default(),
                    started,
                    run,
                    stopped,
                    counters,
                    receive,
                    audio_receive,
                    Some(ready_send),
                )
            });
            ready
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap();
            let started = std::time::Instant::now();
            for i in 0..fps {
                let time = i as f64 / fps as f64;
                output.draw(
                    &mut pane,
                    &frame,
                    &crate::theme::AppTheme::default(),
                    true,
                    time,
                    Some(&send),
                    &stats,
                );
                state
                    .device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .unwrap();
                let audio = vec![[0.01, -0.01]; (48000 / fps) as usize];
                audio_send
                    .send(super::super::audio::Chunk {
                        samples: audio,
                        time,
                        rate: 48000,
                    })
                    .unwrap();
                // Pace like a real performance; the encoding worker stays asynchronous.
                let deadline =
                    started + std::time::Duration::from_secs_f64((i + 1) as f64 / fps as f64);
                if let Some(wait) = deadline.checked_duration_since(std::time::Instant::now()) {
                    std::thread::sleep(wait);
                }
            }
            running.store(false, Ordering::Release);
            let saved = worker.join().unwrap().unwrap();
            eprintln!("Saved {} · {}", saved.path.display(), saved.summary);
            assert_eq!(stats.frames.load(Ordering::Relaxed), fps as u64);
            assert_eq!(stats.missed.load(Ordering::Relaxed), 0);
            assert_eq!(stats.audio_dropped.load(Ordering::Relaxed), 0);
        }
    }
    #[test]
    #[ignore = "manual full-resolution CPU/GPU/readback benchmark; requires GPU"]
    fn benchmark_all_output_paths_at_120_fps() {
        let instance = wgpu::Instance::default();
        let state = block_on(egui_wgpu::RenderState::create(
            &Default::default(),
            &instance,
            None,
            Default::default(),
        ))
        .unwrap();
        let mut frame = crate::analysis::test_audio_frame(&[(120.0, 0.2), (440.0, 0.15)]);
        let theme = crate::theme::AppTheme::default();
        for kind in crate::modules::ModuleKind::ALL {
            let mut pane = crate::modules::ModulePane::new(kind);
            let now = std::time::Instant::now();
            let magnitudes: Arc<[f32]> = frame.bins.iter().map(|b| b.magnitude).collect();
            let rows: Vec<_> = (0..60)
                .map(|i| {
                    Arc::new(crate::capture_history::SpectralFrame {
                        sequence: i + 1,
                        time: now - std::time::Duration::from_secs_f64((59 - i) as f64 / 30.0),
                        sample_rate: frame.sample_rate,
                        fft_size: frame.fft_size,
                        magnitudes: magnitudes.clone(),
                    })
                })
                .collect();
            pane.ingest(&rows);
            let mut output = Output::new(state.clone(), [1920, 1080], 120);
            let (send, receive) = std::sync::mpsc::sync_channel(3);
            let stats = Arc::new(Stats::default());
            let mut timings = Vec::new();
            for i in 0..90 {
                frame.sequence = i + 61;
                let start = std::time::Instant::now();
                output.draw(
                    &mut pane,
                    &frame,
                    &theme,
                    true,
                    i as f64 / 120.0,
                    Some(&send),
                    &stats,
                );
                state
                    .device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .unwrap();
                let pixels = receive
                    .recv_timeout(std::time::Duration::from_secs(2))
                    .unwrap();
                assert_eq!(pixels.pixels.packed(1920).len(), 1920 * 1080 * 4);
                if i >= 30 {
                    timings.push(start.elapsed().as_secs_f64() * 1000.0);
                }
                let period = std::time::Duration::from_secs_f64(1.0 / 120.0);
                if let Some(wait) = period.checked_sub(start.elapsed()) {
                    std::thread::sleep(wait);
                }
            }
            timings.sort_by(f64::total_cmp);
            eprintln!(
                "{}: median {:.3} ms, p95 {:.3} ms, worst {:.3} ms (1080p output + GPU readback)",
                kind.label(),
                timings[30],
                timings[57],
                timings[59]
            );
            assert_eq!(stats.missed.load(Ordering::Relaxed), 0);
        }
    }
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "requires native GPU and native media encoder/decoder"]
    fn media_panes_composite_still_and_playing_video_across_render_contexts() {
        use crate::{
            layers::{Blend, Layer},
            modules::{ModuleKind, ModulePane},
        };
        use std::time::{Duration, Instant};
        let dir = std::env::temp_dir().join(format!("symphos-media-render-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let image_path = dir.join("Still.png");
        image::save_buffer(
            &image_path,
            &[240, 20, 20, 255].repeat(96 * 64),
            96,
            64,
            image::ColorType::Rgba8,
        )
        .unwrap();
        let clip_path = dir.join("Motion.mp4");
        let mut encoder =
            crate::recording::native::Encoder::open(&clip_path, [96, 64], 30, 48000).unwrap();
        for tick in 0..60 {
            let pixel = if tick < 30 {
                [220, 10, 10, 255]
            } else {
                [10, 220, 10, 255]
            };
            let bytes = pixel.repeat(96 * 64);
            let deadline = Instant::now() + Duration::from_secs(5);
            while !encoder.video(&bytes, f64::from(tick) / 30.).unwrap() {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        encoder.finish(2.).unwrap();
        let still = crate::media::files::import(&image_path).unwrap();
        let motion = crate::media::files::import(&clip_path).unwrap();
        let mut panes = [
            ModulePane::new(ModuleKind::Image),
            ModulePane::new(ModuleKind::Video),
        ];
        assert!(panes[0].use_media(still));
        assert!(panes[1].use_media(motion));
        panes[0].layer = Some(Layer {
            order: 0,
            visible: true,
            ..Default::default()
        });
        panes[1].layer = Some(Layer {
            order: 1,
            visible: true,
            opacity: 0.5,
            blend: Blend::Normal,
            ..Default::default()
        });
        let state = block_on(egui_wgpu::RenderState::create(
            &Default::default(),
            &wgpu::Instance::default(),
            None,
            Default::default(),
        ))
        .unwrap();
        let scope = state.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let [mut editor, mut master] = [
            Output::new(state.clone(), [192, 128], 60),
            Output::new(state.clone(), [192, 128], 60),
        ];
        let frame = crate::analysis::AnalysisFrame::default();
        let theme = crate::theme::AppTheme::default();
        let stats = Arc::new(Stats::default());
        let (send, receive) = std::sync::mpsc::sync_channel(3);
        let start = Instant::now();
        let mut observed_blue_mix = false;
        let mut observed_green_mix = false;
        let mut observed_still = false;
        let mut last = [0_u8; 4];
        while start.elapsed() < Duration::from_secs(4) {
            let t = start.elapsed().as_secs_f64();
            editor.draw(&mut panes[1], &frame, &theme, false, t, None, &stats);
            master.draw_scene(
                &mut Scene {
                    master: Default::default(),
                    panes: &mut panes,
                    single: None,
                    layers: &[0, 1],
                    background: Default::default(),
                },
                &frame,
                &theme,
                false,
                t,
                Some(&send),
                &stats,
            );
            state
                .device
                .poll(wgpu::PollType::wait_indefinitely())
                .unwrap();
            let image = receive
                .recv_timeout(Duration::from_secs(2))
                .unwrap()
                .pixels
                .packed(192);
            let position = (64 * 192 + 96) * 4;
            last = image[position..position + 4].try_into().unwrap();
            observed_still |= last[2] > 70;
            observed_blue_mix |= last[0] > 65 && last[2] > 65;
            observed_green_mix |= last[1] > 65 && last[2] > 65;
            if observed_still && observed_blue_mix && observed_green_mix {
                break;
            }
            std::thread::sleep(Duration::from_millis(16));
        }
        assert!(
            observed_still && observed_blue_mix && observed_green_mix,
            "Composite never showed both video colors and the image: {last:?}"
        );
        assert!(block_on(scope.pop()).is_none());
        drop((editor, master, panes));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[ignore = "requires Metal/Vulkan GPU and native MilkDrop renderer"]
    fn all_visualizers_render_to_exact_output_dimensions() {
        let instance = wgpu::Instance::default();
        let state = block_on(egui_wgpu::RenderState::create(
            &Default::default(),
            &instance,
            None,
            Default::default(),
        ))
        .unwrap();
        let scope = state.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let frame = crate::analysis::test_audio_frame(&[
            (65., 0.13),
            (120.0, 0.16),
            (440.0, 0.12),
            (830., 0.08),
            (1550., 0.04),
            (3100., 0.03),
            (7200., 0.024),
        ]);
        let theme = crate::theme::AppTheme::default();
        let previews = std::env::var_os("SYMPHOS_DEFAULT_PREVIEWS");
        let size = if previews.is_some() {
            [720, 540]
        } else {
            [322, 182]
        };
        let frames = if previews.is_some() { 60 } else { 4 };
        if let Some(dir) = &previews {
            std::fs::create_dir_all(dir).unwrap();
        }
        for kind in crate::modules::ModuleKind::ALL {
            let mut pane =
                crate::modules::ModulePane::new_with_palette(kind, crate::colors::Palette::Theme);
            pane.reconcile_signals(&Default::default());
            let mut frame = frame.clone();
            frame.signals = Some(Arc::default());
            let mut history = crate::capture_history::CaptureHistory::default();
            history.reset(frame.capture_epoch);
            let now = std::time::Instant::now();
            for row in 1..=120 {
                frame.sequence = row;
                history.push(
                    &frame,
                    now - std::time::Duration::from_secs_f64((120 - row) as f64 / 30.),
                );
            }
            pane.ingest_input(&history.since(0), &frame);
            let mut output = Output::new(state.clone(), size, 60);
            let (send, receive) = std::sync::mpsc::sync_channel(3);
            let stats = Arc::new(Stats::default());
            for i in 0..frames {
                frame.sequence += 1;
                history.push(&frame, std::time::Instant::now());
                pane.ingest_input(&history.since(frame.sequence - 1), &frame);
                output.draw(
                    &mut pane,
                    &frame,
                    &theme,
                    true,
                    i as f64 / 60.0,
                    Some(&send),
                    &stats,
                );
                state
                    .device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .unwrap();
                let image = receive
                    .recv_timeout(std::time::Duration::from_secs(2))
                    .unwrap();
                let bytes = image.pixels.packed(size[0] as usize);
                assert_eq!(
                    bytes.len(),
                    (size[0] * size[1] * 4) as usize,
                    "{}",
                    kind.label()
                );
                if i == frames - 1
                    && let Some(dir) = &previews
                {
                    let mut rgba = bytes.clone();
                    for pixel in rgba.as_chunks_mut::<4>().0 {
                        pixel.swap(0, 2);
                    }
                    image::save_buffer(
                        std::path::Path::new(dir).join(format!("{kind:?}.png")),
                        &rgba,
                        size[0],
                        size[1],
                        image::ColorType::Rgba8,
                    )
                    .unwrap();
                }
                assert!(
                    bytes.as_chunks::<4>().0.iter().all(|p| p[3] > 0),
                    "opaque canvas for {}",
                    kind.label()
                );
                std::thread::sleep(std::time::Duration::from_millis(17));
            }
            assert_eq!(stats.missed.load(Ordering::Relaxed), 0);
            eprintln!("Output validated: {}", kind.label());
        }
        assert!(block_on(scope.pop()).is_none());
    }
}
