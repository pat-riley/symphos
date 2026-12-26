//! Opt-in diagnostics window; fixed-size sampling adds no permanent UI chrome.
mod capture;
use crate::help::HoverHelp;
use egui::{self, Color32};
use std::{
    collections::{BTreeMap, VecDeque},
    time::{Duration, Instant},
};

/// Keep an absolute cadence instead of adding event-loop wakeup latency to
/// every frame. Input-driven early frames do not move the scheduled deadline.
#[derive(Default)]
pub struct Pacer {
    next: Option<Instant>,
    period: Duration,
}
impl Pacer {
    pub fn delay(&mut self, started: Instant, finished: Instant, fps: u32) -> Duration {
        let period = Duration::from_secs_f64(1.0 / f64::from(fps.max(1)));
        let deadline = match self.next {
            Some(next) if self.period == period => {
                if started < next {
                    next
                } else {
                    // Skip elapsed deadlines after a hitch; never queue catch-up frames.
                    let elapsed = started.duration_since(next).as_nanos();
                    let missed = elapsed / period.as_nanos() + 1;
                    next + period.mul_f64(missed as f64)
                }
            }
            _ => started + period,
        };
        self.period = period;
        self.next = Some(deadline);
        deadline.saturating_duration_since(finished)
    }
}

#[derive(Clone, Copy)]
pub struct Context {
    pub target: u32,
    pub capture_epoch: u64,
    pub audio_sequence: u64,
    pub audio_rate: u32,
    pub audio_peak: [f32; 2],
    pub dropped_samples: u64,
    pub panes: usize,
    pub signals: usize,
    pub paused: usize,
    pub minimized: bool,
}
impl Default for Context {
    fn default() -> Self {
        Self {
            target: 60,
            capture_epoch: 0,
            audio_sequence: 0,
            audio_rate: 0,
            audio_peak: [0.; 2],
            dropped_samples: 0,
            panes: 0,
            signals: 0,
            paused: 0,
            minimized: false,
        }
    }
}
#[derive(Default)]
pub struct Monitor {
    pub open: bool,
    intervals: VecDeque<f32>,
    cpu: VecDeque<f32>,
    panes: BTreeMap<String, f32>,
    pub context: Context,
    pub master: Option<([u32; 2], u32, f32, u64)>,
    started: Option<Instant>,
    frames: u64,
    slow_frames: u64,
    worst: f32,
    capture: Option<capture::Capture>,
    last_capture: Option<Instant>,
    capture_notice: Option<String>,
}
fn push(samples: &mut VecDeque<f32>, value: f32) {
    if samples.len() == 600 {
        samples.pop_front();
    }
    samples.push_back(value);
}
fn percentile(samples: &VecDeque<f32>, percentile: f32) -> f32 {
    let mut values: Vec<_> = samples.iter().copied().collect();
    values.sort_by(f32::total_cmp);
    values
        .get(((values.len().saturating_sub(1)) as f32 * percentile).round() as usize)
        .copied()
        .unwrap_or(0.0)
}
impl Monitor {
    pub fn begin(&mut self, interval: Duration) {
        self.started.get_or_insert_with(Instant::now);
        let ms = interval.as_secs_f32() * 1000.0;
        self.frames += 1;
        self.worst = self.worst.max(ms);
        if ms > 1500.0 / self.context.target.max(1) as f32 {
            self.slow_frames += 1;
        }
        push(&mut self.intervals, ms);
        self.panes.clear();
    }
    pub fn pane(&mut self, label: String, elapsed: Duration) {
        self.panes.insert(label, elapsed.as_secs_f32() * 1000.0);
    }
    pub fn finish(&mut self, elapsed: Duration) {
        push(&mut self.cpu, elapsed.as_secs_f32() * 1000.0);
        if self.capture.is_some()
            && self
                .last_capture
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(1))
        {
            self.last_capture = Some(Instant::now());
            let c = self.context;
            let (size, target, actual, skipped) = self.master.unwrap_or(([0, 0], 0, 0., 0));
            let line = format!(
                "{:.3},{},{},{:.3},{:.3},{:.3},{:.3},{},{:.3},{},{},{},{},{},{},{},{},{},{:.3},{},{},{},{:.7},{:.7}",
                self.started.map_or(0.0, |t| t.elapsed().as_secs_f64()),
                self.frames,
                c.target,
                percentile(&self.intervals, 0.5),
                percentile(&self.intervals, 0.95),
                percentile(&self.intervals, 0.99),
                self.worst,
                self.slow_frames,
                percentile(&self.cpu, 0.95),
                c.capture_epoch,
                c.dropped_samples,
                c.panes,
                c.signals,
                c.paused,
                c.minimized,
                size[0],
                size[1],
                target,
                actual,
                skipped,
                c.audio_sequence,
                c.audio_rate,
                c.audio_peak[0],
                c.audio_peak[1]
            );
            if !self.capture.as_ref().unwrap().sample(line) {
                self.capture = None;
                self.capture_notice = Some("Capture ended; see Issue log for details.".into());
            }
        }
    }
    pub fn start_capture(&mut self, path: std::path::PathBuf) {
        match capture::Capture::start(path) {
            Ok(capture) => {
                self.capture = Some(capture);
                self.last_capture = None;
                self.capture_notice = None;
            }
            Err(error) => self.capture_notice = Some(error.to_string()),
        }
    }
    pub fn stop_capture(&mut self) {
        if let Some(capture) = self.capture.take() {
            self.capture_notice = Some(format!("Saved: {}", capture.path.display()));
        }
    }
    fn reset(&mut self) {
        self.intervals.clear();
        self.cpu.clear();
        self.frames = 0;
        self.slow_frames = 0;
        self.worst = 0.0;
        self.started = Some(Instant::now());
    }
    pub fn show(&mut self, ctx: &egui::Context, target: u32) {
        if !self.open {
            return;
        }
        let mut open = self.open;
        egui::Window::new("Performance").open(&mut open).default_width(560.0).show(ctx, |ui| {
            let budget = 1000.0 / target.max(1) as f32;
            ui.heading(format!("{target} FPS · {budget:.2} ms frame budget"));
            ui.weak("Rolling 600 frames. Collection stays bounded while this window is closed.");
            ui.separator();
            egui::Grid::new("frame-metrics").num_columns(2).spacing([28.0,8.0]).show(ui, |ui| {
                for (name, value) in [
                    ("Frame interval · median", percentile(&self.intervals,0.5)),
                    ("Frame interval · 95th percentile", percentile(&self.intervals,0.95)),
                    ("Frame interval · 99th percentile", percentile(&self.intervals,0.99)),
                    ("Frame interval · worst", percentile(&self.intervals,1.0)),
                    ("UI CPU work · 95th percentile", percentile(&self.cpu,0.95)),
                ] { ui.label(name); ui.monospace(format!("{value:.2} ms")); ui.end_row(); }
                ui.label("Frames over 1.5× budget");
                ui.monospace(self.intervals.iter().filter(|t| **t > budget*1.5).count().to_string()); ui.end_row();
            });
            ui.label(format!("Session: {:.0} min · {} frames · {} slow frames · worst {:.2} ms",self.started.map_or(0.0,|t|t.elapsed().as_secs_f64()/60.0),self.frames,self.slow_frames,self.worst));
            ui.small("Session slow frames exceed 1.5× the selected frame budget. Pause, minimizing and frame-target changes also affect these counts.");
            let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(),110.0), egui::Sense::hover());
            let ceiling = (budget*3.0).max(percentile(&self.intervals,0.99)).max(1.0);
            let y = |ms:f32| rect.bottom() - (ms/ceiling).clamp(0.0,1.0)*rect.height();
            ui.painter().hline(rect.x_range(),y(budget),egui::Stroke::new(1.0,ui.visuals().selection.bg_fill));
            let points: Vec<_> = self.intervals.iter().enumerate().map(|(i,ms)| egui::pos2(rect.left()+i as f32/599.0*rect.width(),y(*ms))).collect();
            if points.len()>1 {ui.painter().add(egui::Shape::line(points,egui::Stroke::new(1.0,Color32::from_rgb(80,190,180))));}
            if let Some((size, target, actual, skipped)) = self.master {
                ui.separator();
                ui.strong("Master render");
                ui.label(format!("{} × {} px · {:.1} / {target} FPS", size[0], size[1], actual));
                ui.label(format!("Frames skipped while GPU was busy: {skipped}"));
            }
            ui.separator(); ui.strong("Current visualizer CPU preparation");
            for (label, ms) in &self.panes { ui.horizontal(|ui| {ui.label(label);ui.monospace(format!("{ms:.2} ms"));}); }
            ui.weak("GPU execution is asynchronous and is not included in these CPU timings. Display scheduling, recording, window occlusion and other apps can affect frame intervals. 120 FPS requires a compatible display and a scene that fits its 8.33 ms budget.");
            ui.weak("Fidelity stays unchanged: diagnostics never reduce quality automatically.");
            if ui.button("Reset measurements").clicked(){ self.reset(); }
            if let Some(capture)=&self.capture {
                ui.small(format!("Capturing diagnostics: {}",capture.path.display()));
                if ui.button("Stop diagnostic capture").clicked() {self.stop_capture();}
            } else if ui.button("Capture session diagnostics").help_text("Save frame timing, audio levels, capture drops and process memory once a second. Uses a bounded background writer and stops at 10 MB. No audio or images are recorded.").clicked() {
                let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();
                let path=crate::workspace::directory().join(format!("performance-{stamp}-{}.csv",std::process::id()));
                self.start_capture(path);
            }
            if let Some(notice)=&self.capture_notice {ui.small(notice);}
        });
        self.open = open;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn session_hitches_survive_rolling_window_and_reset_clears_them() {
        let mut m = Monitor::default();
        m.begin(Duration::from_millis(80));
        for _ in 0..1200 {
            m.begin(Duration::from_millis(16));
            m.finish(Duration::from_millis(2));
        }
        assert_eq!(m.frames, 1201);
        assert_eq!(m.slow_frames, 1);
        assert_eq!(m.worst, 80.0);
        assert!(percentile(&m.intervals, 1.0) < 17.0);
        assert_eq!(m.intervals.len(), 600);
        assert_eq!(m.cpu.len(), 600);
        m.reset();
        assert_eq!(m.frames, 0);
        assert_eq!(m.slow_frames, 0);
        assert_eq!(m.worst, 0.0);
    }
    #[test]
    fn pacing_compensates_wakeup_delay_without_bursts_or_timer_drift() {
        let mut pacer = Pacer::default();
        let start = Instant::now();
        let period = Duration::from_secs_f64(1.0 / 120.0);
        assert_eq!(pacer.delay(start, start, 120), period);
        let late = start + period + Duration::from_micros(700);
        let finished = late + Duration::from_micros(500);
        assert_eq!(
            pacer.delay(late, finished, 120),
            period - Duration::from_micros(1200)
        );
        // A mouse event before the next deadline does not restart the clock.
        let early = start + period + Duration::from_millis(2);
        assert_eq!(
            pacer.delay(early, early, 120),
            period - Duration::from_millis(2)
        );
        let hitch = start + Duration::from_secs(2);
        let wait = pacer.delay(hitch, hitch, 120);
        assert!(wait <= period && wait > Duration::ZERO);
        assert_eq!(
            pacer.delay(hitch, hitch, 60),
            Duration::from_secs_f64(1.0 / 60.0)
        );
    }
    #[test]
    fn catches_hitches_that_average_fps_hides_and_bounds_history() {
        let mut m = Monitor::default();
        for _ in 0..600 {
            m.begin(Duration::from_micros(8333));
        }
        m.begin(Duration::from_millis(60));
        assert_eq!(m.intervals.len(), 600);
        assert!(percentile(&m.intervals, 0.5) < 8.34);
        assert!(percentile(&m.intervals, 1.0) > 59.9);
    }
}
