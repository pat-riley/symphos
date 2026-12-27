//! A rolling view of accepted encoder samples. Nothing here reads back the GPU
//! or touches the audio callback. The encoder can discard UI work under load.
use crate::theme::AppTheme;
use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, TextureHandle, Ui, Vec2};
use std::collections::VecDeque;

const WINDOW: f64 = 12.;
const IMAGE_INTERVAL: f64 = 0.5;
const PEAKS_PER_SECOND: usize = 60;

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(super) enum Sample {
    Video(f64, egui::ColorImage),
    Audio(f64, f32),
}

#[cfg(target_os = "macos")]
pub(super) fn thumbnail(bytes: &[u8], stride: usize, [w, h]: [u32; 2]) -> egui::ColorImage {
    let stride = if stride == 0 { w as usize * 4 } else { stride };
    let scale = 96. / w.max(h) as f64;
    let width = (w as f64 * scale).round().max(1.) as usize;
    let height = (h as f64 * scale).round().max(1.) as usize;
    let mut pixels = Vec::with_capacity(width * height);
    for y in 0..height {
        let row = (2 * y + 1) * h as usize / (2 * height) * stride;
        for x in 0..width {
            let i = row + (2 * x + 1) * w as usize / (2 * width) * 4;
            pixels.push(Color32::from_rgb(bytes[i + 2], bytes[i + 1], bytes[i]));
        }
    }
    egui::ColorImage::new([width, height], pixels)
}

#[cfg(target_os = "macos")]
pub(super) fn sample_video(time: f64, next: &mut f64) -> bool {
    if time < *next {
        return false;
    }
    *next = ((time / IMAGE_INTERVAL).floor() + 1.) * IMAGE_INTERVAL;
    true
}

struct Picture {
    time: f64,
    image: Option<egui::ColorImage>,
    texture: Option<TextureHandle>,
}
#[derive(Default)]
pub(super) struct Timeline {
    pictures: VecDeque<Picture>,
    peaks: VecDeque<(u64, f32)>,
    pub elapsed: f64,
}
impl Timeline {
    pub fn push(&mut self, sample: Sample) {
        match sample {
            Sample::Video(time, image) => {
                self.pictures.push_back(Picture {
                    time,
                    image: Some(image),
                    texture: None,
                });
                while self.pictures.len() > (WINDOW / IMAGE_INTERVAL) as usize + 2 {
                    self.pictures.pop_front();
                }
            }
            Sample::Audio(time, peak) => {
                let tick = (time * PEAKS_PER_SECOND as f64) as u64;
                if let Some((last, level)) = self.peaks.back_mut()
                    && *last == tick
                {
                    *level = level.max(peak);
                } else {
                    self.peaks.push_back((tick, peak));
                }
                while self.peaks.len() > (WINDOW as usize + 1) * PEAKS_PER_SECOND {
                    self.peaks.pop_front();
                }
            }
        }
    }

    pub fn paint(&mut self, ui: &Ui, rect: Rect, theme: &AppTheme, recording: bool) {
        if rect.width() < 96. || rect.height() < 58. {
            return;
        }
        let p = ui.painter_at(rect);
        let ink = theme.muted;
        let font = FontId::proportional(10.);
        let width = if rect.width() < 220. { 0. } else { 43. };
        let left = rect.left() + width;
        // On tall lanes show fewer seconds so each thumbnail stays recognizable.
        let window =
            ((rect.width() - width) / (rect.height() * 0.38)).clamp(4., WINDOW as f32) as f64;
        let start = (self.elapsed - window + 0.15).max(0.);
        let scale = (rect.width() - width) / window as f32;
        let x = |t: f64| left + (t - start) as f32 * scale;
        let head = x(self.elapsed);
        let top = rect.top() + 16.;
        let middle = top + (rect.bottom() - top) * 0.53;
        let video = Rect::from_min_max(Pos2::new(left, top), Pos2::new(rect.right(), middle - 1.));
        let audio = Rect::from_min_max(Pos2::new(left, middle + 1.), rect.max);
        let field = theme.navigation.lerp_to_gamma(Color32::BLACK, 0.28);
        for (lane, title, color) in [
            (video, "Video", theme.accent),
            (audio, "Audio", theme.accent_alt),
        ] {
            if width > 0. {
                p.text(
                    Pos2::new(rect.left(), lane.center().y),
                    Align2::LEFT_CENTER,
                    title,
                    font.clone(),
                    ink,
                );
            }
            p.rect_filled(lane, 1., field);
            if head > left {
                p.rect_filled(
                    Rect::from_min_max(lane.min, Pos2::new(head, lane.bottom())),
                    0.,
                    color.gamma_multiply(0.11),
                );
            }
        }
        let step = if scale > 40. {
            1
        } else if scale > 21. {
            2
        } else {
            4
        };
        for t in start.ceil() as u64..=(start + window) as u64 {
            let tx = x(t as f64);
            p.vline(
                tx,
                top - 3. ..=rect.bottom(),
                Stroke::new(1., ink.gamma_multiply(0.15)),
            );
            if t.is_multiple_of(step) && tx + 32. < rect.right() {
                p.text(
                    Pos2::new(tx + 2., rect.top()),
                    Align2::LEFT_TOP,
                    format!("{:02}:{:02}", t / 60, t % 60),
                    FontId::monospace(10.),
                    ink,
                );
            }
        }
        let strip = p.with_clip_rect(video);
        for picture in &mut self.pictures {
            let x0 = x(picture.time);
            let x1 = x(picture.time + IMAGE_INTERVAL).min(head);
            if x1 <= left || x1 <= x0 {
                continue;
            }
            if let Some(image) = picture.image.take() {
                picture.texture = Some(ui.ctx().load_texture(
                    "recording-frame",
                    image,
                    egui::TextureOptions::LINEAR,
                ));
            }
            if let Some(texture) = &picture.texture {
                let cell = Rect::from_min_max(
                    Pos2::new(x0, top),
                    Pos2::new(x0 + scale * IMAGE_INTERVAL as f32, video.bottom()),
                );
                let mut uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.));
                let ratio = cell.aspect_ratio() / texture.aspect_ratio();
                if ratio < 1. {
                    uv = uv.shrink2(Vec2::new((1. - ratio) * 0.5, 0.));
                } else {
                    uv = uv.shrink2(Vec2::new(0., (1. - 1. / ratio) * 0.5));
                }
                strip
                    .with_clip_rect(Rect::from_min_max(cell.min, Pos2::new(x1, cell.bottom())))
                    .image(texture.id(), cell, uv, Color32::WHITE);
            }
        }
        p.hline(
            audio.x_range(),
            audio.center().y,
            Stroke::new(1., ink.gamma_multiply(0.22)),
        );
        let waveform = p.with_clip_rect(audio);
        let stroke = Stroke::new((scale / PEAKS_PER_SECOND as f32).max(1.), theme.accent_alt);
        for &(tick, peak) in &self.peaks {
            let tx = x(tick as f64 / PEAKS_PER_SECOND as f64);
            if tx < left || tx > head {
                continue;
            }
            let height = (peak.clamp(0., 1.).sqrt() * audio.height() * 0.47).max(0.6);
            waveform.vline(
                tx,
                audio.center().y - height..=audio.center().y + height,
                stroke,
            );
        }
        let mark = if recording { super::REC } else { theme.accent };
        p.vline(head, top - 3. ..=rect.bottom(), Stroke::new(1.5, mark));
        p.circle_filled(Pos2::new(head, top - 2.), 2.5, mark);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_keeps_peaks_and_stays_bounded() {
        let mut history = Timeline::default();
        for i in 0..3600 {
            let time = i as f64 / 60.;
            history.push(Sample::Audio(time, 0.8));
            history.push(Sample::Audio(time, 0.1));
            if i % 30 == 0 {
                history.push(Sample::Video(
                    time,
                    egui::ColorImage::filled([1, 1], Color32::BLUE),
                ));
            }
        }
        assert!(history.pictures.len() <= 26);
        assert!(history.peaks.len() <= 780);
        assert!(history.peaks.iter().all(|(_, v)| *v == 0.8));
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn filmstrip_handles_padded_bgra_rows() {
        let mut bytes = vec![0; 512 * 96];
        bytes[512..516].copy_from_slice(&[11, 22, 33, 255]);
        let image = thumbnail(&bytes, 512, [96, 96]);
        assert_eq!(image[(0, 1)], Color32::from_rgb(33, 22, 11));
    }
}
