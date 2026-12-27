use super::*;
use crate::analysis::AnalysisSettings;
use std::f32::consts::TAU;

fn tone(i: usize, hz: f32) -> f32 {
    (TAU * hz * (i as f32 / 48000.)).sin()
}

fn frame(samples: impl Fn(usize) -> StereoSample) -> AnalysisFrame {
    let settings = AnalysisSettings {
        smoothing: 0.,
        ..Default::default()
    };
    let pcm: Vec<_> = (0..24000).map(samples).collect();
    let mut f = Analyzer::new(settings.fft_size, settings.window)
        .analyze(&pcm, 0, 48000, 2, &settings, 1, 0);
    f.sample_end = 24000;
    f
}
fn group() -> (Bank, [u64; 7]) {
    let mut bank = Bank::default();
    let ids = Part::ALL.map(|p| bank.add_part(p, audio::Connection::Main).unwrap());
    (bank, ids)
}

fn hit(i: usize, part: Part) -> f32 {
    if i < 22000 {
        return 0.;
    }
    let t = i - 22000;
    let noise = |lo: f32| {
        (0..64)
            .map(|j| tone(t + j * j, lo + 53.7 * j as f32))
            .sum::<f32>()
            / 14.
    };
    let signal = match part {
        Part::Snare => noise(760.) + 0.32 * tone(t, 190.),
        Part::Hats => noise(7200.),
        Part::Kick => 0.8 * tone(t, 90.),
        _ => unreachable!(),
    };
    signal * (-(t as f32) / 940.).exp()
}

#[test]
fn drum_estimates_prefer_the_matching_burst_and_fire_controls() {
    let (bank, ids) = group();
    for p in [Part::Kick, Part::Snare, Part::Hats] {
        let f = frame(|i| [hit(i, p); 2]);
        let snapshot = Processor::default().step(&bank, &f, 0.02, true);
        let levels = ids.map(|id| snapshot.audio[&id].frame.mix_rms);
        let id = ids[p as usize];
        let level = levels[p as usize];
        assert!(level > 0.01, "{p:?}: {levels:?}");
        for other in [Part::Kick, Part::Snare, Part::Hats] {
            if other != p {
                assert!(levels[other as usize] < level * 0.25, "{p:?}: {levels:?}");
            }
        }
        assert!(
            snapshot.values[&id].event.id > 0,
            "{p:?}: {:?}",
            snapshot.values[&id]
        );
    }
}

#[test]
fn part_waveform_and_full_input_share_the_same_modulation_and_clock() {
    let mut bank = Bank::default();
    let isolated = bank.add_part(Part::Snare, audio::Connection::Main).unwrap();
    let full = bank.add_part(Part::Snare, audio::Connection::Main).unwrap();
    bank.channels[1].full_audio = true;
    assert!(bank.valid());
    let decoded: Bank = serde_json::from_slice(&serde_json::to_vec(&bank).unwrap()).unwrap();
    assert_eq!(decoded, bank);
    let f = frame(|i| [0.25 * tone(i, 94.) + hit(i, Part::Snare); 2]);
    let mut processor = Processor::default();
    let out = processor.step(&bank, &f, 0.02, true);
    let part = &out.audio[&isolated].frame;
    assert_eq!(out.audio[&full].frame.waveform_left, f.waveform_left);
    assert!(
        part.waveform_left[20000..21200]
            .iter()
            .all(|s| s.abs() < 0.002)
    );
    assert!(part.mix_rms > 0.01);
    assert_eq!(part.sample_end, f.sample_end);
    assert!((part.latency_ms - f.latency_ms - 21.333).abs() < 0.01);
    assert_eq!(out.values[&full].value, out.values[&isolated].value);
    assert!(out.values[&full].value > 0.);
    let same = processor.step(&bank, &f, 0.03, true);
    assert!(Arc::ptr_eq(part, &same.audio[&isolated].frame));
    let mut silent = frame(|_| [0.; 2]);
    silent.capture_epoch = 1;
    let reset = processor.step(&bank, &silent, 0.04, true);
    assert_eq!(reset.audio[&isolated].frame.mix_rms, 0.);
    assert_eq!(reset.values[&isolated].event.id, 0);
    assert_ne!(
        reset.audio[&isolated].revision,
        out.audio[&isolated].revision
    );
}

#[test]
fn steady_bass_center_and_side_harmonics_have_distinct_audio() {
    let (bank, ids) = group();
    let f = frame(|i| {
        let center = 0.24 * tone(i, 468.75) + 0.2 * tone(i, 93.75);
        let side = 0.15 * tone(i, 1406.25);
        [center + side, center - side]
    });
    let out = Processor::default().step(&bank, &f, 0.02, true);
    let get = |p: Part| &out.audio[&ids[p as usize]].frame;
    for (p, hz) in [
        (Part::Bass, 93.75),
        (Part::Vocals, 468.75),
        (Part::Lead, 468.75),
    ] {
        let audio = get(p);
        assert!(
            (audio.dominant_frequency_hz - hz).abs() < 15.,
            "{p:?}: {}",
            audio.dominant_frequency_hz
        );
        assert!(audio.mix_rms > 0.06);
    }
    assert!(get(Part::Guitar).rms[0] > get(Part::Guitar).mix_rms * 3.);
    for p in [Part::Kick, Part::Snare, Part::Hats] {
        assert!(get(p).mix_rms < 0.003, "{p:?} {}", get(p).mix_rms);
    }
}

#[test]
#[ignore = "local timing probe for the Signals worker"]
fn measure_seven_part_tick() {
    let (bank, _) = group();
    let mut processor = Processor::default();
    let settings = AnalysisSettings::default();
    let mut analyzer = Analyzer::new(settings.fft_size, settings.window);
    let pcm: Vec<_> = (0..24000)
        .map(|i| {
            [
                tone(i, 93.75) * 0.2 + hit(i, Part::Snare),
                tone(i, 375.) * 0.3 + hit(i, Part::Hats),
            ]
        })
        .collect();
    let mut times = Vec::new();
    for i in 0..200 {
        let mut f = analyzer.analyze(
            &pcm,
            (i * 400) % pcm.len(),
            48000,
            2,
            &settings,
            i as u64 + 1,
            0,
        );
        f.sample_end = (24000 + i * 400) as u64;
        let start = Instant::now();
        std::hint::black_box(processor.step(&bank, &f, (i + 1) as f64 / 120., true));
        if i >= 10 {
            times.push(start.elapsed());
        }
    }
    times.sort();
    eprintln!(
        "7 parts, 48 kHz, 400 samples/tick: median {:?}, p95 {:?}, max {:?}",
        times[times.len() / 2],
        times[times.len() * 95 / 100],
        times.last().unwrap()
    );
}

#[test]
fn repeating_snare_over_bass_does_not_trigger_other_drums() {
    let (bank, ids) = group();
    let mut processor = Processor::default();
    let settings = AnalysisSettings::default();
    let mut analyzer = Analyzer::new(settings.fft_size, settings.window);
    let drum: Vec<_> = (0..2000).map(|i| hit(22000 + i, Part::Snare)).collect();
    let mut pcm: Vec<_> = (0..24000).map(|i| [0.23 * tone(i, 96.); 2]).collect();
    let mut events = [0; 3];
    let mut counts = [0; 3];
    for tick in 0..60 {
        let start = tick * 800;
        for i in start..start + 800 {
            let drum_sample = drum.get((i + 6000) % 12000).copied().unwrap_or_default();
            pcm[i % 24000] = [0.23 * tone(i, 96.) + drum_sample; 2];
        }
        let mut f = analyzer.analyze(
            &pcm,
            (start + 800) % 24000,
            48000,
            2,
            &settings,
            tick as u64 + 1,
            0,
        );
        f.sample_end = (24000 + start + 800) as u64;
        let snapshot = processor.step(&bank, &f, (tick + 1) as f64 / 60., true);
        for j in 0..3 {
            let next = snapshot.values[&ids[j]].event.id;
            if next != 0 && next != events[j] {
                counts[j] += 1;
                events[j] = next;
            }
        }
    }
    assert_eq!(counts, [0, 4, 0]);
}

#[test]
fn fast_hats_follow_short_retrigger_intervals() {
    let mut bank = Bank::default();
    let hat = bank.add_part(Part::Hats, audio::Connection::Main).unwrap();
    let mut processor = Processor::default();
    let settings = AnalysisSettings {
        analysis_fps: 120,
        ..Default::default()
    };
    let mut analyzer = Analyzer::new(settings.fft_size, settings.window);
    let pulse: Vec<_> = (0..840).map(|i| hit(22000 + i, Part::Hats)).collect();
    let mut pcm = vec![[0.; 2]; 24000];
    let mut last = 0;
    let mut count = 0;
    for tick in 0..60 {
        let start = tick * 400;
        for (i, sample) in pcm.iter_mut().enumerate().skip(start).take(400) {
            *sample = [pulse.get(i % 3000).copied().unwrap_or_default(); 2];
        }
        let mut f = analyzer.analyze(
            &pcm,
            (start + 400) % 24000,
            48000,
            2,
            &settings,
            tick as u64 + 1,
            0,
        );
        f.sample_end = (24000 + start + 400) as u64;
        let snapshot = processor.step(&bank, &f, (tick + 1) as f64 / 120., true);
        let id = snapshot.values[&hat].event.id;
        if id != 0 && id != last {
            count += 1;
            last = id;
        }
    }
    assert_eq!(count, 8);
}
