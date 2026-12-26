//! MIDI real-time transport, separate from controller events and MIDI learn.
use std::time::Instant;

#[derive(Clone, Debug, Default)]
pub struct Clock {
    pub ticks: u64,
    pub bpm: Option<f32>,
    pub last: Option<Instant>,
    pub running: bool,
    pub epoch: u64,
    #[cfg(any(target_os = "macos", test))]
    stopped: bool,
    #[cfg(any(target_os = "macos", test))]
    interval: Option<(Instant, u32)>,
}

#[cfg(any(target_os = "macos", test))]
impl Clock {
    pub(super) fn receive(&mut self, byte: u8, now: Instant) {
        match byte {
            0xfa => {
                self.ticks = 0;
                self.epoch += 1;
                self.running = true;
                self.stopped = false;
                self.last = None;
                self.interval = None;
            }
            0xfb => {
                self.running = true;
                self.stopped = false;
                self.last = None;
                self.interval = None;
            }
            0xfc => {
                self.running = false;
                self.stopped = true;
            }
            0xf8 => {
                // Estimate over a quarter note, avoiding callback scheduling jitter.
                if self
                    .last
                    .is_some_and(|last| now.saturating_duration_since(last).as_millis() > 500)
                {
                    self.interval = None;
                    self.bpm = None;
                }
                if let Some((start, n)) = self.interval {
                    let seconds = now.saturating_duration_since(start).as_secs_f32();
                    if n >= 24 || (self.bpm.is_none() && n >= 6) {
                        let bpm = 60. * n as f32 / (24. * seconds);
                        if (20.0..=400.).contains(&bpm) {
                            self.bpm = Some(self.bpm.map_or(bpm, |old| old * 0.35 + bpm * 0.65));
                        }
                        self.interval = Some((now, 1));
                    } else {
                        self.interval = Some((start, n + 1));
                    }
                } else {
                    self.interval = Some((now, 1));
                }
                self.last = Some(now);
                if !self.stopped {
                    self.running = true;
                    self.ticks += 1;
                }
            }
            _ => {}
        }
    }
}
