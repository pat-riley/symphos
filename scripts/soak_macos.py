#!/usr/bin/env python3
"""Run the native development app for at least the requested wall-clock duration.

An isolated workspace, generated stereo audio, live outputs and real movie
files exercise the production render and storage paths. ffprobe and ffmpeg
verify each finished recording after the playback session has ended.
"""
import argparse
import csv
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parent.parent
EXPECTED = {
    "1080p120-h264": (1920, 1080, 120, "h264"),
    "4k60-hevc": (3840, 2160, 60, "hevc"),
    "4k60-hevc-balanced": (3840, 2160, 60, "hevc"),
    "portrait60-h264": (1080, 1920, 60, "h264"),
    "long-1080p120-hevc": (1920, 1080, 120, "hevc"),
}


def events(directory):
    path = directory / "events.jsonl"
    if not path.exists():
        return []
    result = []
    for line in path.read_text().splitlines():
        try:
            result.append(json.loads(line))
        except json.JSONDecodeError:
            # A monitor may read just as the diagnostic process appends a row.
            continue
    return result


def rows(directory):
    path = directory / "performance.csv"
    if not path.exists():
        return []
    with path.open(newline="") as stream:
        return [row for row in csv.DictReader(stream) if row.get("footprint_bytes")]


def percentile(values, fraction):
    ordered = sorted(values)
    return ordered[round((len(ordered) - 1) * fraction)] if ordered else None


def performance(directory):
    sample = rows(directory)
    if not sample:
        return {"samples": 0}
    time_values = [float(row["seconds"]) for row in sample]
    footprints = [int(row["footprint_bytes"]) / (1024**2) for row in sample]
    resident = [int(row["resident_bytes"]) / (1024**2) for row in sample]
    stable = [row for row in sample if int(row["master_target_fps"]) > 0]
    # The same output dimensions can correspond to a live preview or recorder.
    # Keep stage/recording events available to distinguish those intervals.
    # An output format may reset its counters. Sum positive deltas per format.
    busy = 0
    for first, second in zip(stable, stable[1:]):
        if all(first[k] == second[k] for k in ("master_width", "master_height", "master_target_fps")):
            busy += max(0, int(second["master_gpu_busy_skips"]) - int(first["master_gpu_busy_skips"]))
    groups = {}
    for row in stable:
        name = f'{row["master_width"]}x{row["master_height"]}@{row["master_target_fps"]}'
        groups.setdefault(name, []).append(float(row["master_render_fps"]))
    medians = {name: {"median_fps": round(statistics.median(values), 2), "p05_fps": percentile(values, .05), "samples": len(values)} for name, values in groups.items()}
    # First and last ten minutes use the same scene and output size. Discard
    # first-minute warmup and compare stable end-of-run memory in that workload.
    initial = [footprint for t, footprint in zip(time_values, footprints) if 60 <= t < 120]
    final = [footprint for t, footprint in zip(time_values, footprints) if time_values[-1] - 120 <= t <= time_values[-1] - 60]
    minimized = [row for row in stable if row["minimized"] == "true"]
    return {
        "samples": len(sample), "elapsed_seconds": round(time_values[-1] - time_values[0], 3),
        "largest_sample_gap_seconds": round(max((b - a for a, b in zip(time_values, time_values[1:])), default=0), 3),
        "editor_frames": int(sample[-1]["frames"]),
        "audio_dropped_samples": int(sample[-1]["dropped_samples"]),
        "cpu_frame_p95_ms_median": statistics.median(float(row["cpu_p95_ms"]) for row in sample),
        "resident_mib": {"first": round(resident[0], 2), "last": round(resident[-1], 2), "peak": round(max(resident), 2)},
        "footprint_mib": {"first": round(footprints[0], 2), "last": round(footprints[-1], 2), "peak": round(max(footprints), 2),
                          "comparison_start_median": round(statistics.median(initial), 2) if initial else None,
                          "comparison_end_median": round(statistics.median(final), 2) if final else None},
        "master_gpu_busy_skip_delta": busy, "master": medians,
        "minimized_editor_samples": len(minimized),
        "minimized_master_median_fps": round(statistics.median(float(row["master_render_fps"]) for row in minimized), 2) if minimized else None,
    }


def verify_clip(path, ffprobe, ffmpeg):
    width, height, fps, codec = EXPECTED[path.stem]
    raw = subprocess.run([ffprobe, "-v", "error", "-show_streams", "-show_format", "-of", "json", str(path)], capture_output=True, text=True, check=True)
    data = json.loads(raw.stdout)
    video = next(stream for stream in data["streams"] if stream["codec_type"] == "video")
    audio = next((stream for stream in data["streams"] if stream["codec_type"] == "audio"), {})
    duration = float(data["format"]["duration"])
    frames = int(video.get("nb_frames", "0"))
    video_duration = float(video.get("duration", duration))
    audio_duration = float(audio.get("duration", 0))
    # Decode all frames using hardware acceleration when available. Decode
    # errors and silent/missing streams count as verification failures.
    decoded = subprocess.run([ffmpeg, "-v", "error", "-xerror", "-hwaccel", "videotoolbox", "-i", str(path), "-map", "0:v:0", "-map", "0:a:0", "-f", "null", "-"], capture_output=True, text=True)
    audio_probe = subprocess.run([ffmpeg, "-hide_banner", "-nostats", "-i", str(path), "-vn", "-af", "volumedetect", "-f", "null", "-"], capture_output=True, text=True)
    level = next((line.strip().split("mean_volume:", 1)[-1].strip() for line in audio_probe.stderr.splitlines() if "mean_volume:" in line), None)
    # Check real picture content at several positions, including motion. A
    # successfully decoded black or frozen file is still a failed take.
    pictures = []
    for fraction in (0.15, 0.40, 0.65, 0.85):
        frame = subprocess.run([ffmpeg, "-v", "error", "-ss", str(duration * fraction), "-i", str(path), "-map", "0:v:0", "-frames:v", "1", "-vf", "scale=64:64,format=rgb24", "-f", "rawvideo", "pipe:1"], capture_output=True)
        if frame.returncode == 0 and len(frame.stdout) == 64 * 64 * 3:
            pictures.append(frame.stdout)
    picture_contrast = [percentile(list(picture), .99) - percentile(list(picture), .01) for picture in pictures]
    picture_motion = [round(statistics.mean(abs(a - b) for a, b in zip(first, second)), 2) for first, second in zip(pictures, pictures[1:])]
    color = {key: video.get(key) for key in ("color_space", "color_primaries", "color_transfer")}
    valid = ((video["width"], video["height"], video["codec_name"]) == (width, height, codec)
             and all(value == "bt709" for value in color.values())
             and audio.get("codec_name") == "aac" and audio.get("channels") == 2
             and audio.get("sample_rate") == "48000" and decoded.returncode == 0
             and audio_probe.returncode == 0 and level is not None and level != "-inf dB"
             and len(pictures) == 4 and max(picture_contrast) > 10 and max(picture_motion) > 0.2
             and float(level.split()[0]) > -80 and abs(video_duration - audio_duration) < 0.25)
    return {"file": path.name, "ok": valid, "target_fps": fps, "actual_average_fps": round(frames / max(duration, 0.001), 2), "frames": frames, "duration_seconds": duration, "video_seconds": video_duration, "audio_seconds": audio_duration, "audio_mean_volume": level, "picture_contrast": picture_contrast, "picture_motion": picture_motion, "size_bytes": path.stat().st_size, "codec": video["codec_name"], "width": video["width"], "height": video["height"], **color, "decode_error": decoded.stderr[-1000:] if decoded.returncode else None}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--duration", type=int, default=3600)
    parser.add_argument("--directory", type=Path, required=True)
    parser.add_argument("--app", type=Path, default=ROOT / "target/dev/Symphos Dev.app")
    parser.add_argument("--summarize", action="store_true", help="Verify files from an existing completed run instead of launching the app")
    args = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("The native encoder soak requires macOS.")
    if not 60 <= args.duration <= 86400:
        parser.error("Duration must be between 60 and 86400 seconds.")
    ffprobe, ffmpeg = shutil.which("ffprobe"), shutil.which("ffmpeg")
    if not ffprobe or not ffmpeg:
        parser.error("Install ffprobe and ffmpeg to verify recorded media.")
    directory = args.directory.resolve()
    exit_code = None
    wall_seconds = None
    started_at = None
    ended_at = None
    if not args.summarize:
        directory.mkdir(parents=True, exist_ok=False)
        (directory / "reliability-isolated").touch()
        executable = args.app.resolve() / "Contents/MacOS/symphos"
        env = dict(os.environ, SYMPHOS_DEV_DIR=str(directory), RUST_LOG="symphos=info,wgpu_core=warn")
        start = time.monotonic()
        started_at = datetime.now(timezone.utc).isoformat()
        with (directory / "app.log").open("w") as log:
            process = subprocess.Popen([str(executable), "--dev", "--demo-audio", f"--reliability-seconds={args.duration}"], cwd=ROOT, env=env, stdout=log, stderr=log)
            print(f"Native app PID {process.pid}; output {directory}", flush=True)
            try:
                while process.poll() is None:
                    if time.monotonic() - start > args.duration + 180:
                        raise RuntimeError("Diagnostic app did not finish within its finalization allowance")
                    try:
                        process.wait(timeout=30)
                    except subprocess.TimeoutExpired:
                        log_rows = rows(directory)
                        print(f"{time.monotonic()-start:.0f}s · {len(log_rows)} samples · {json.dumps(log_rows[-1] if log_rows else {})}", flush=True)
                exit_code = process.returncode
            finally:
                if process.poll() is None:
                    # Only the child of this test may be terminated.
                    process.terminate()
                    process.wait(timeout=30)
        wall_seconds = time.monotonic() - start
        ended_at = datetime.now(timezone.utc).isoformat()
        (directory / "process.json").write_text(json.dumps({"exit_code": exit_code, "wall_seconds": wall_seconds, "started_at": started_at, "ended_at": ended_at}, indent=2))
    elif (directory / "process.json").exists():
        info = json.loads((directory / "process.json").read_text())
        exit_code, wall_seconds = info["exit_code"], info["wall_seconds"]
        started_at, ended_at = info.get("started_at"), info.get("ended_at")
    event_rows = events(directory)
    clips = []
    for path in sorted(directory.glob("*.mp4")):
        if path.stem not in EXPECTED:
            continue
        print(f"Verifying {path.name}", flush=True)
        try:
            clips.append(verify_clip(path, ffprobe, ffmpeg))
        except (subprocess.CalledProcessError, KeyError, ValueError, StopIteration) as error:
            clips.append({"file": path.name, "ok": False, "error": str(error)})
    finished = next((entry for entry in event_rows if entry["event"] == "finished"), None)
    roundtrip = next((entry for entry in event_rows if entry["event"] == "project_roundtrip"), None)
    clip_events = [entry for entry in event_rows if entry["event"] in ("clip_start", "clip_complete")]
    samples = [entry["detail"] for entry in event_rows if entry["event"] == "sample"]
    storage_notices = sorted({sample["storage_notice"] for sample in samples if sample.get("storage_notice")})
    max_issues = max((sample["issues"] for sample in samples), default=0)
    capture_audio_drops = sum(entry["detail"]["status"].get("completed", {}).get("audio_dropped", 0) for entry in clip_events if entry["event"] == "clip_complete")
    metrics = performance(directory)
    summary = {"wall_seconds": wall_seconds, "started_at": started_at, "ended_at": ended_at, "exit_code": exit_code, "completed": finished, "project_roundtrip": roundtrip,
               "storage_notices": storage_notices, "max_reported_issues": max_issues, "recording_audio_dropped_samples": capture_audio_drops,
               "performance": metrics, "recordings": clips, "recording_events": clip_events}
    expected_clips = {f"{name}.mp4" for name in EXPECTED}
    ok = bool(exit_code == 0 and wall_seconds and wall_seconds >= args.duration
              and finished and finished["elapsed"] >= args.duration
              and roundtrip and roundtrip["detail"]["ok"]
              and {clip["file"] for clip in clips} == expected_clips
              and all(clip["ok"] for clip in clips)
              and not storage_notices and max_issues == 0
              and not finished["detail"]["storage_notice"] and finished["detail"]["issues"] == 0
              and capture_audio_drops == 0 and metrics.get("audio_dropped_samples") == 0
              and metrics.get("elapsed_seconds", 0) >= args.duration - 5
              and metrics.get("largest_sample_gap_seconds", 999) <= 5
              and (args.duration < 180 or metrics.get("minimized_editor_samples", 0) > 0))
    summary["ok"] = ok
    (directory / "summary.json").write_text(json.dumps(summary, indent=2))
    print(json.dumps(summary, indent=2), flush=True)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
