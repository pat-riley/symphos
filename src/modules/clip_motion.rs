//! Render-time interpolation. The pane owns the destination, including while
//! saving a project, copying a clip, changing a knob or interrupting a fade.
use super::*;
use crate::scenes::launch::{Animation, Scope};
use egui::Vec2;

pub(super) struct Motion {
    start: Instant,
    seconds: f32,
    animation: Animation,
    kind: ModuleKind,
    from: ModuleSettings,
}

pub(crate) trait ClipMotion {
    fn blend_from(&mut self, from: &Self, blend: Blend);
}

#[derive(Clone, Copy)]
pub(crate) struct Blend {
    scope: Scope,
    camera: bool,
    period: f32,
    t: f32,
}
impl Blend {
    pub(crate) fn nested(self, camera: bool) -> Self {
        Self {
            camera: self.camera || camera,
            ..self
        }
    }
    pub(crate) fn scalar(self, to: &mut f32, from: f32, camera: bool, angle: bool) {
        if *to == from
            || (self.scope != Scope::Both
                && (self.camera || camera) != (self.scope == Scope::Camera))
        {
            return;
        }
        let mut delta = *to - from;
        if angle {
            let half = self.period * 0.5;
            delta = (delta + half).rem_euclid(self.period) - half;
        }
        *to = from + delta * self.t;
    }
}
impl Motion {
    fn sample(&self, target: &ModuleSettings, now: Instant) -> Option<ModuleSettings> {
        let t = now.saturating_duration_since(self.start).as_secs_f32() / self.seconds;
        if t >= 1. || self.kind != target.kind() {
            return None;
        }
        let mut sample = target.clone();
        sample.blend_from(
            &self.from,
            Blend {
                scope: self.animation.scope,
                camera: false,
                period: if matches!(self.kind, ModuleKind::Flux | ModuleKind::Strata) {
                    360.
                } else {
                    std::f32::consts::TAU
                },
                t: self.animation.curve.sample(t),
            },
        );
        Some(sample)
    }
}

impl ModulePane {
    pub(crate) fn transition_clip(
        &mut self,
        saved: &PaneState,
        animation: Option<Animation>,
        bpm: f32,
        now: Instant,
    ) {
        let previous = self.clip_motion.take();
        self.clip_motion = animation
            .filter(|_| {
                self.kind == saved.kind
                    && !matches!(self.kind, ModuleKind::Milkdrop | ModuleKind::External)
            })
            .map(|animation| {
                let target = self.copy_settings();
                let from = previous
                    .and_then(|m| m.sample(&target, now))
                    .unwrap_or(target);
                // Start at the on-screen orbit position, not the stored orbit origin.
                let motion = self.camera_runtime[self.kind as usize].take_visible_motion();
                self.apply_live_settings(&from);
                if self.kind == ModuleKind::Waterfall {
                    self.waterfall.stop_camera_motion();
                } else if let Some(motion) = motion
                    && let Some(module) = self.controlled_camera()
                {
                    module
                        .camera()
                        .navigate_gamepad(Vec2::ZERO, Vec2::ZERO, Some(motion));
                }
                Motion {
                    start: now,
                    seconds: animation.seconds(bpm),
                    animation,
                    kind: self.kind,
                    from: self.copy_settings(),
                }
            });
        self.apply_clip(saved);
    }

    pub(crate) fn animation_progress(&self) -> Option<f32> {
        let m = self.clip_motion.as_ref()?;
        let t = m.start.elapsed().as_secs_f32() / m.seconds;
        (t < 1. && self.kind == m.kind).then_some(t)
    }

    pub(super) fn begin_motion_frame(&mut self, now: Instant) -> Option<ModuleSettings> {
        let motion = self.clip_motion.as_ref()?;
        let target = self.copy_settings();
        if let Some(settings) = motion.sample(&target, now) {
            self.apply_live_settings(&settings);
            Some(target)
        } else {
            self.clip_motion = None;
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn camera_parameter_scopes_and_interruption_keep_destination_intact() {
        let mut pane = ModulePane::new(ModuleKind::Waterfall);
        let settings = |yaw, height| {
            let mut s = pane.copy_settings();
            crate::macros::set_many(&mut s, &[("yaw".into(), yaw), ("height".into(), height)]);
            s
        };
        let a = settings(3., 0.2);
        let b = settings(-3., 1.2);
        pane.paste_settings(&b);
        let saved = pane.snapshot();
        let now = Instant::now();
        for scope in [Scope::Both, Scope::Camera, Scope::Parameters] {
            pane.clip_motion = None;
            pane.paste_settings(&a);
            pane.transition_clip(
                &saved,
                Some(Animation {
                    scope,
                    ..Default::default()
                }),
                120.,
                now,
            );
            let mid = now + Duration::from_millis(500);
            let original = pane.begin_motion_frame(mid).unwrap();
            let sample = pane.copy_settings();
            let yaw = crate::macros::get(&sample, "yaw").unwrap();
            let height = crate::macros::get(&sample, "height").unwrap();
            assert!(
                (yaw - if scope == Scope::Parameters {
                    -3.
                } else {
                    std::f64::consts::PI
                })
                .abs()
                    < 0.001
            );
            assert!((height - if scope == Scope::Camera { 1.2 } else { 0.7 }).abs() < 0.001);
            pane.apply_live_settings(&original);
            assert_eq!(pane.copy_settings(), b);
            pane.transition_clip(&saved, Some(Animation::default()), 120., mid);
            let target = pane.begin_motion_frame(mid).unwrap();
            assert_eq!(pane.copy_settings(), sample);
            pane.apply_live_settings(&target);
            assert!(
                pane.begin_motion_frame(mid + Duration::from_secs(1))
                    .is_none()
            );
            assert_eq!(pane.copy_settings(), b);
        }
    }
}
