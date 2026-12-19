//! Development-only signal generator: no device access and no sound output.
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use super::{AudioEvent, AudioSource, AudioStatus, SourceKind};
use crate::analysis::AnalysisRuntime;

pub struct DemoEngine {
    pub analysis: AnalysisRuntime,
    events: mpsc::Receiver<AudioEvent>,
    sender: mpsc::Sender<AudioEvent>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl DemoEngine {
    pub fn start() -> Self {
        let (mut producer, consumer) = rtrb::RingBuffer::new(65_536);
        let drops = Arc::new(AtomicU64::new(0));
        let analysis = AnalysisRuntime::start(
            consumer,
            Arc::new(AtomicU32::new(48_000)),
            Arc::new(AtomicU32::new(2)),
            drops.clone(),
        );
        let stop = Arc::new(AtomicBool::new(false));
        let signal_stop = stop.clone();
        let reliability = std::env::args().any(|arg| arg.starts_with("--reliability-seconds="));
        let worker = thread::Builder::new()
            .name("symphos-demo".into())
            .spawn(move || {
                let start = Instant::now();
                let mut cursor = 0_u64;
                while !signal_stop.load(Ordering::Acquire) {
                    for _ in 0..480 {
                        let sample = if reliability {
                            reliability_signal(cursor)
                        } else {
                            signal(cursor)
                        };
                        if producer.push(sample).is_err() {
                            drops.fetch_add(1, Ordering::Relaxed);
                        }
                        cursor += 1;
                    }
                    let deadline = start + Duration::from_secs_f64(cursor as f64 / 48_000.0);
                    if let Some(wait) = deadline.checked_duration_since(Instant::now()) {
                        thread::sleep(wait);
                    }
                    // Do not generate a burst to catch up after a suspended process.
                    if start.elapsed().as_secs_f64() - cursor as f64 / 48_000.0 > 0.1 {
                        cursor = (start.elapsed().as_secs_f64() * 48_000.0) as u64;
                    }
                }
            })
            .expect("start development signal");
        let (sender, events) = mpsc::channel();
        Self {
            analysis,
            events,
            sender,
            stop,
            worker: Some(worker),
        }
    }
    pub fn refresh_sources(&self) {
        let _ = self.sender.send(AudioEvent::Sources(vec![AudioSource {
            global_id: 0,
            node_name: "demo:speakers".into(),
            display_name: "Demo audio · generated stereo".into(),
            kind: SourceKind::SystemOutput,
        }]));
        let _ = self.sender.send(AudioEvent::Status(AudioStatus::Streaming));
    }
    pub fn select_source(&self) {
        let _ = self.sender.send(AudioEvent::Status(AudioStatus::Streaming));
    }
    pub fn drain_events(&self) -> std::vec::IntoIter<AudioEvent> {
        self.events.try_iter().collect::<Vec<_>>().into_iter()
    }
}
impl Drop for DemoEngine {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
fn signal(index: u64) -> [f32; 2] {
    let time = index as f64 / 48_000.0;
    let cycle = (time * 2.0).fract();
    let bass = (-cycle * 9.0).exp() * (std::f64::consts::TAU * 110.0 * time).sin() * 0.45;
    let shimmer = 0.5 + 0.5 * (time * 0.4).sin();
    [
        (bass
            + 0.15 * (std::f64::consts::TAU * 440.0 * time).sin()
            + 0.08 * shimmer * (std::f64::consts::TAU * 1760.0 * time).sin()) as f32,
        (bass
            + 0.13 * (std::f64::consts::TAU * 660.0 * time).sin()
            + 0.07 * shimmer * (std::f64::consts::TAU * 2200.0 * time).sin()) as f32,
    ]
}

/// Deterministic musical diagnostic input with quiet passages, percussion,
/// melody, stereo contrast and periodic silence. Never sent to speakers.
fn reliability_signal(index: u64) -> [f32; 2] {
    use std::f64::consts::TAU;
    let time = index as f64 / 48_000.;
    let beat = time * 2.;
    let kick_time = beat.fract() * 0.5;
    let kick = (TAU * (48. * kick_time + 2.0 * (1. - (-kick_time * 30.).exp()))).sin()
        * (-kick_time * 20.).exp()
        * 0.37;
    let note = [55., 65.406, 49., 73.416][(beat as usize / 8) % 4];
    let voice = |frequency: f64| (TAU * frequency * time).sin();
    let bass = (voice(note) + 0.18 * voice(note * 2.)) * 0.17 * (1. - (-kick_time * 24.).exp());
    let arpeggio = [1., 1.5, 2., 2.5, 3., 2., 1.5, 1.][(beat * 2.) as usize % 8];
    let lead = voice(note * 4. * arpeggio) * (-((beat * 2.).fract()) * 3.).exp() * 0.10;
    let chime = voice(6300.) * voice(8021.) * (-((beat * 4.).fract()) * 19.).exp() * 0.11;
    let chord = (voice(note * 4.) + voice(note * 5.) + voice(note * 6.)) * 0.035;
    let bar = time.rem_euclid(120.);
    let gain = if bar < 20. {
        0.13
    } else if bar < 100. {
        0.75
    } else if bar < 106. {
        0.
    } else {
        1.
    };
    [
        ((kick + bass + lead + chord + chime) * gain).clamp(-0.98, 0.98) as f32,
        ((kick + bass + lead * 0.6 + chord * 1.1 - chime * 0.75) * gain).clamp(-0.98, 0.98) as f32,
    ]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generated_signal_is_bounded_stereo_and_drives_real_analysis() {
        for index in 0..48_000 {
            let sample = signal(index);
            assert!(sample.iter().all(|v| v.is_finite() && v.abs() < 1.0));
        }
        assert_ne!(signal(1234)[0], signal(1234)[1]);
        let engine = DemoEngine::start();
        let deadline = Instant::now() + Duration::from_secs(2);
        while engine.analysis.snapshot.load().sequence == 0 {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(5));
        }
        assert!(engine.analysis.snapshot.load().rms[0] > 0.01);
    }
    #[test]
    fn reliability_score_exercises_silence_quiet_and_loud_stereo() {
        for seconds in [1, 35, 101, 108] {
            let rms = (0..4800)
                .map(|i| {
                    let stereo = reliability_signal(seconds * 48000 + i);
                    assert!(stereo.iter().all(|v| v.is_finite() && v.abs() <= 0.98));
                    stereo[0] * stereo[0] + stereo[1] * stereo[1]
                })
                .sum::<f32>()
                / 9600.;
            match seconds {
                1 => assert!(rms > 0.0001 && rms < 0.01),
                101 => assert_eq!(rms, 0.),
                _ => assert!(rms > 0.005),
            }
        }
    }
}
