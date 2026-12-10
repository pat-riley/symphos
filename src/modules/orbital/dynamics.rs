//! A bounded five-body spring/contact solver. Only orb poses reach the GPU;
//! the particle cloud stays entirely in GPU storage.
use super::OrbitalSettings;
use crate::analysis::AnalysisFrame;

const STEP: f64 = 1.0 / 240.0;
const SEEDS: [[f32; 3]; 5] = [
    [-0.8, 0.35, 0.4],
    [0.65, 0.5, 0.1],
    [0.1, -0.7, 0.5],
    [0.2, 0.05, -0.9],
    [-0.5, -0.5, -0.45],
];
type V = [f32; 3];
fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(v: V, k: f32) -> V {
    v.map(|x| x * k)
}
fn dot(a: V, b: V) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}
fn length(v: V) -> f32 {
    dot(v, v).sqrt()
}
fn unit(v: V) -> V {
    mul(v, 1.0 / length(v).max(0.0001))
}
fn limit(v: V, max: f32) -> V {
    mul(v, (max / length(v).max(0.0001)).min(1.0))
}
fn hash(n: u32) -> f32 {
    let x = n.wrapping_mul(747796405).wrapping_add(2891336453);
    let x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277803737);
    ((x >> 22) ^ x) as f32 / u32::MAX as f32
}

pub(super) fn visual_radius(
    s: &OrbitalSettings,
    i: usize,
    time: f32,
    level: f32,
    burst: f32,
) -> f32 {
    s.radius
        * s.orb_scale
        * (1.0 + s.orb_size_variation * (hash(i as u32 + 719) - 0.5))
        * (1.0
            + s.orb_pulse
                * (time * s.orb_pulse_rate * std::f32::consts::TAU + i as f32 * 1.7).sin())
        * (1.0 + level * s.orb_audio_size)
        * (1.0 + burst * s.orb_burst_size)
}
#[derive(Clone, Default)]
pub(super) struct Cluster {
    positions: [V; 5],
    velocities: [V; 5],
    radii: [f32; 5],
    levels: [f32; 5],
    impacts: [f32; 5],
    count: usize,
    accumulator: f64,
    pub previous: [[f32; 4]; 5],
}
impl Cluster {
    pub fn clear_audio(&mut self) {
        self.levels.fill(0.0);
        self.impacts.fill(0.0);
    }
    pub fn poses(&self) -> [[f32; 4]; 5] {
        std::array::from_fn(|i| {
            [
                self.positions[i][0],
                self.positions[i][1],
                self.positions[i][2],
                self.radii[i],
            ]
        })
    }
    pub fn motion(&self) -> [[f32; 4]; 5] {
        std::array::from_fn(|i| {
            [
                self.velocities[i][0],
                self.velocities[i][1],
                self.velocities[i][2],
                self.impacts[i],
            ]
        })
    }
    fn radius(s: &OrbitalSettings, i: usize, time: f32, level: f32, burst: f32) -> f32 {
        visual_radius(s, i, time, level, burst).clamp(0.02, 2.5)
    }

    pub fn update(
        &mut self,
        s: &OrbitalSettings,
        frame: &AnalysisFrame,
        live: bool,
        dt: f32,
        time: f32,
        burst: f32,
    ) {
        if s.orb_arrangement != 0 {
            self.count = 0;
            return;
        }
        let count = s.attractors as usize;
        if self.count != count {
            *self = Self::default();
            self.count = count;
            for (i, seed) in SEEDS.iter().enumerate().take(count) {
                self.radii[i] = Self::radius(s, i, time, 0.0, 0.0);
                self.positions[i] = mul(*seed, self.radii[i] * 1.4);
                self.velocities[i] = mul([seed[2], -seed[0] * 0.4, -seed[1]], 0.15);
            }
            for _ in 0..16 {
                self.contacts(s, [0.0; 5]);
            }
        }
        self.previous = self.poses();
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let mut targets = [0.0_f32; 5];
        if live {
            // Logarithmic bass-to-treble territories give the balls independent
            // sizes. Fall back to level when a source has no spectral analysis.
            if frame.log_bands.is_empty() {
                targets.fill(if frame.mix_rms.is_finite() {
                    (frame.mix_rms * 4.0).clamp(0.0, 1.0)
                } else {
                    0.0
                });
            } else {
                for band in frame.log_bands.iter() {
                    if !band.center_hz.is_finite()
                        || !band.dbfs.is_finite()
                        || band.center_hz < 20.0
                    {
                        continue;
                    }
                    let t = (band.center_hz / 20.0).ln() / 1000.0_f32.ln();
                    let i = ((t.clamp(0.0, 0.99999) * count as f32) as usize).min(count - 1);
                    targets[i] = targets[i].max(((band.dbfs + 60.0) / 48.0).clamp(0.0, 1.0));
                }
            }
        }
        self.accumulator += (dt.min(1.0 / 15.0)) as f64;
        while self.accumulator + 1.0e-9 >= STEP {
            self.accumulator = (self.accumulator - STEP).max(0.0);
            let h = STEP as f32;
            let mut growth = [0.0; 5];
            for i in 0..count {
                let old = self.levels[i];
                let tau = if targets[i] > old {
                    0.035
                } else {
                    (s.response_ms * 0.001).max(0.02)
                };
                self.levels[i] += (targets[i] - old) * (1.0 - (-h / tau).exp());
                let rise = (self.levels[i] - old).max(0.0);
                let n = unit(self.positions[i]);
                let kick = unit(add(n, mul([n[2], -n[0], n[1]], 0.35)));
                self.velocities[i] =
                    add(self.velocities[i], mul(kick, rise * s.orb_audio_kick * 6.0));
                self.velocities[i] = mul(
                    add(
                        self.velocities[i],
                        mul(self.positions[i], -s.orb_gravity * h),
                    ),
                    (-s.orb_damping * h).exp(),
                );
                self.velocities[i] = limit(self.velocities[i], 6.0);
                self.positions[i] = limit(add(self.positions[i], mul(self.velocities[i], h)), 8.0);
                let r = Self::radius(s, i, time - self.accumulator as f32, self.levels[i], burst);
                growth[i] = ((r - self.radii[i]) / h).clamp(-8.0, 8.0);
                self.radii[i] = r;
                self.impacts[i] =
                    (self.impacts[i] * (-h / 0.18).exp()).max((growth[i] * 0.12).clamp(0.0, 1.0));
            }
            for _ in 0..8 {
                self.contacts(s, growth);
            }
        }
    }
    fn contacts(&mut self, s: &OrbitalSettings, growth: [f32; 5]) {
        for a in 0..self.count {
            for b in a + 1..self.count {
                let delta = sub(self.positions[b], self.positions[a]);
                let distance = length(delta);
                let contact = (self.radii[a] + self.radii[b]) * s.orb_aspect.max(1.0);
                if distance >= contact {
                    continue;
                }
                let n = if distance > 0.0001 {
                    mul(delta, 1.0 / distance)
                } else {
                    unit(sub(SEEDS[b], SEEDS[a]))
                };
                let ia = 1.0 / self.radii[a].powi(3).max(0.008);
                let ib = 1.0 / self.radii[b].powi(3).max(0.008);
                let correction = (contact - distance + 0.00005) / (ia + ib);
                self.positions[a] = sub(self.positions[a], mul(n, correction * ia));
                self.positions[b] = add(self.positions[b], mul(n, correction * ib));
                let closing = dot(sub(self.velocities[b], self.velocities[a]), n)
                    - growth[a].max(0.0)
                    - growth[b].max(0.0);
                if closing < 0.0 {
                    let impulse = -(1.0 + s.orb_restitution) * closing / (ia + ib);
                    self.velocities[a] = limit(sub(self.velocities[a], mul(n, impulse * ia)), 6.0);
                    self.velocities[b] = limit(add(self.velocities[b], mul(n, impulse * ib)), 6.0);
                    if closing < -0.15 {
                        let impact = (-closing * 0.2).min(1.0);
                        self.impacts[a] = self.impacts[a].max(impact);
                        self.impacts[b] = self.impacts[b].max(impact);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(c: &mut Cluster, s: &OrbitalSettings, frame: &AnalysisFrame, frames: usize, fps: usize) {
        for i in 0..frames {
            c.update(
                s,
                frame,
                true,
                1.0 / fps as f32,
                (i + 1) as f32 / fps as f32,
                0.0,
            );
        }
    }
    #[test]
    fn default_cluster_settles_in_a_tight_nonpenetrating_group() {
        let s = OrbitalSettings::default();
        assert!(s.orb_field_enabled && s.orb_solid);
        assert!(!s.show_grid && !s.show_axes && !s.show_gizmo);
        assert_eq!(s.orb_arrangement, 0);
        let mut c = Cluster::default();
        run(&mut c, &s, &AnalysisFrame::default(), 600, 60);
        for a in 0..c.count {
            assert!(
                length(c.positions[a]) < 1.1,
                "not clustered: {:?}",
                c.positions
            );
            for b in a + 1..c.count {
                assert!(
                    length(sub(c.positions[a], c.positions[b])) >= c.radii[a] + c.radii[b] - 0.002
                );
            }
        }
    }
    #[test]
    fn contacts_exchange_momentum_and_rebound_instead_of_overlapping() {
        let s = OrbitalSettings {
            orb_restitution: 0.8,
            ..Default::default()
        };
        let mut c = Cluster {
            count: 2,
            ..Default::default()
        };
        c.radii = [0.5; 5];
        c.positions[0] = [-0.45, 0.0, 0.0];
        c.positions[1] = [0.45, 0.0, 0.0];
        c.velocities[0] = [1.0, 0.0, 0.0];
        c.velocities[1] = [-1.0, 0.0, 0.0];
        c.contacts(&s, [0.0; 5]);
        assert!((c.velocities[0][0] + 0.8).abs() < 0.001);
        assert!((c.velocities[1][0] - 0.8).abs() < 0.001);
        assert!(length(sub(c.positions[0], c.positions[1])) >= 1.0);
        assert!(c.impacts[0] > 0.0 && c.impacts[1] > 0.0);
    }
    #[test]
    fn audio_changes_frequency_local_sizes_and_size_driven_collisions() {
        let s = OrbitalSettings {
            orb_audio_kick: 0.0,
            ..Default::default()
        };
        let silent = AnalysisFrame::default();
        let mut c = Cluster::default();
        run(&mut c, &s, &silent, 300, 60);
        let before = c.radii;
        let frame = AnalysisFrame {
            log_bands: vec![
                crate::analysis::SpectrumBand {
                    center_hz: 60.0,
                    dbfs: -6.0,
                },
                crate::analysis::SpectrumBand {
                    center_hz: 6000.0,
                    dbfs: -90.0,
                },
            ]
            .into(),
            ..Default::default()
        };
        run(&mut c, &s, &frame, 12, 60);
        assert!(c.radii[0] > before[0] * 1.8);
        assert!((c.radii[3] - before[3]).abs() < 0.001);
        assert!(c.impacts.iter().any(|&v| v > 0.05));
        assert!(
            c.velocities.iter().any(|&v| length(v) > 0.15),
            "expanding balls must push each other even with Audio impulse at zero"
        );
        let poses = c.poses();
        let motion = c.motion();
        c.update(&s, &silent, false, 0.0, 100.0, 0.0);
        assert_eq!(poses, c.poses());
        assert_eq!(motion, c.motion());
        run(&mut c, &s, &silent, 300, 60);
        for (a, b) in c.radii.iter().zip(before).take(c.count) {
            assert!((a - b).abs() < 0.001);
        }
    }
    #[test]
    fn fixed_steps_agree_across_display_rates_and_geometric_mode_is_separate() {
        let s = OrbitalSettings::default();
        let mut reference = Cluster::default();
        run(&mut reference, &s, &AnalysisFrame::default(), 240, 60);
        for fps in [30, 120] {
            let mut c = Cluster::default();
            run(&mut c, &s, &AnalysisFrame::default(), fps * 4, fps);
            for (a, b) in c.positions.iter().zip(reference.positions).take(c.count) {
                assert!(length(sub(*a, b)) < 0.003);
            }
        }
        let mut s = s;
        s.orb_arrangement = 1;
        reference.update(&s, &AnalysisFrame::default(), true, 1.0 / 60.0, 5.0, 0.0);
        assert_eq!(reference.count, 0);
        s.orb_arrangement = 0;
        s.attractors = 5;
        reference.update(&s, &AnalysisFrame::default(), true, 1.0 / 60.0, 5.0, 0.0);
        assert_eq!(reference.count, 5);
        assert!(reference.poses().iter().flatten().all(|x| x.is_finite()));
    }
    #[test]
    fn pulsing_audio_collisions_agree_at_30_60_and_120_fps() {
        let s = OrbitalSettings::default();
        let simulate = |fps: usize| {
            let mut c = Cluster::default();
            let mut frame = AnalysisFrame::default();
            for i in 0..fps * 4 {
                frame.mix_rms = if (i * 120 / fps) % 60 < 12 { 0.2 } else { 0.01 };
                c.update(
                    &s,
                    &frame,
                    true,
                    1.0 / fps as f32,
                    (i + 1) as f32 / fps as f32,
                    0.0,
                );
            }
            c
        };
        let reference = simulate(60);
        for fps in [30, 120] {
            let other = simulate(fps);
            for i in 0..reference.count {
                assert!(length(sub(reference.positions[i], other.positions[i])) < 0.01);
                assert!((reference.radii[i] - other.radii[i]).abs() < 0.002);
            }
        }
    }
    #[test]
    fn maximum_controls_and_invalid_audio_remain_finite_and_instances_are_independent() {
        let mut s = OrbitalSettings {
            attractors: 5,
            radius: 0.7,
            orb_scale: 5.0,
            orb_aspect: 3.0,
            orb_gravity: 60.0,
            orb_damping: 0.0,
            orb_restitution: 1.0,
            orb_audio_kick: 4.0,
            ..Default::default()
        };
        s.sanitize();
        let mut c = Cluster::default();
        let untouched = Cluster::default();
        let mut frame = AnalysisFrame::default();
        for i in 0..600 {
            frame.mix_rms = if i % 30 == 0 { f32::NAN } else { 0.3 };
            c.update(&s, &frame, true, 1.0 / 30.0, i as f32 / 30.0, 0.0);
            assert!(c.poses().iter().flatten().all(|x| x.is_finite()));
            assert!(c.positions.iter().all(|&p| length(p) < 50.0));
            assert!(c.velocities.iter().all(|&v| length(v) < 6.001));
        }
        assert_eq!(untouched.count, 0);
        assert_eq!(untouched.poses(), [[0.0; 4]; 5]);
        c.clear_audio();
        assert_eq!(c.levels, [0.0; 5]);
        assert_eq!(c.impacts, [0.0; 5]);
    }

    #[test]
    #[ignore = "manual bounded five-body CPU timing"]
    fn benchmark_magnosphere_cluster() {
        let s = OrbitalSettings {
            attractors: 5,
            ..Default::default()
        };
        let mut c = Cluster::default();
        let mut frame = AnalysisFrame::default();
        let start = std::time::Instant::now();
        for i in 0..20_000 {
            frame.mix_rms = if i % 30 < 8 { 0.2 } else { 0.01 };
            c.update(&s, &frame, true, 1.0 / 60.0, i as f32 / 60.0, 0.0);
            std::hint::black_box(c.poses());
        }
        eprintln!(
            "Magnosphere 5-body spring/collision solve: {:.2} µs/frame (20,000 frames, 240 Hz substeps, dev optimized)",
            start.elapsed().as_secs_f64() * 1e6 / 20_000.0
        );
        assert!(c.poses().iter().flatten().all(|x| x.is_finite()));
    }
}
