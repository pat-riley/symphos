//! Opt-in bounded diagnostic capture. Disk writes and memory queries stay off the UI thread.
use std::{
    fs::OpenOptions,
    io::{BufWriter, Write},
    path::PathBuf,
    sync::mpsc::{SyncSender, sync_channel},
    thread::JoinHandle,
};

pub(super) struct Capture {
    sender: Option<SyncSender<String>>,
    worker: Option<JoinHandle<()>>,
    pub path: PathBuf,
}
impl Capture {
    pub fn start(path: PathBuf) -> std::io::Result<Self> {
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        let (sender, receiver) = sync_channel::<String>(2);
        let worker = std::thread::spawn(move || {
            let mut file = BufWriter::new(file);
            let header = "seconds,frames,target_fps,interval_median_ms,interval_p95_ms,interval_p99_ms,session_worst_ms,session_slow_frames,cpu_p95_ms,capture_epoch,dropped_samples,panes,signals,paused_panes,minimized,master_width,master_height,master_target_fps,master_render_fps,master_gpu_busy_skips,audio_sequence,audio_rate,peak_left,peak_right,resident_bytes,footprint_bytes\n";
            if file.write_all(header.as_bytes()).is_err() {
                return;
            }
            let mut bytes = header.len();
            while let Ok(mut line) = receiver.recv() {
                if bytes >= 10_000_000 {
                    crate::issues::record(
                        "Performance capture",
                        "10 MB capture limit reached; start a new capture to continue.",
                    );
                    break;
                }
                let (resident, footprint) = memory();
                line.push_str(&format!(",{resident},{footprint}\n"));
                bytes += line.len();
                if let Err(error) = file.write_all(line.as_bytes()).and_then(|_| file.flush()) {
                    crate::issues::record("Performance capture", &error.to_string());
                    break;
                }
            }
        });
        Ok(Self {
            sender: Some(sender),
            worker: Some(worker),
            path,
        })
    }
    pub fn sample(&self, line: String) -> bool {
        match self.sender.as_ref().unwrap().try_send(line) {
            Ok(()) | Err(std::sync::mpsc::TrySendError::Full(_)) => true,
            Err(std::sync::mpsc::TrySendError::Disconnected(_)) => false,
        }
    }
}
impl Drop for Capture {
    fn drop(&mut self) {
        self.sender.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
fn memory() -> (String, String) {
    #[cfg(target_os = "macos")]
    {
        let (mut resident, mut footprint) = (0, 0);
        // SAFETY: native function fills the two stack-owned values on success.
        if unsafe { symphos_memory(&mut resident, &mut footprint) } == 0 {
            return (resident.to_string(), footprint.to_string());
        }
    }
    #[cfg(target_os = "linux")]
    {
        // VmRSS is process-resident memory; physical footprint is macOS-specific.
        if let Ok(status) = std::fs::read_to_string("/proc/self/status")
            && let Some(kib) = status
                .lines()
                .find(|l| l.starts_with("VmRSS:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|v| v.parse::<u64>().ok())
        {
            return ((kib * 1024).to_string(), String::new());
        }
    }
    (String::new(), String::new())
}
#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn symphos_memory(resident: *mut u64, footprint: *mut u64) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capture_flushes_bounded_rows_and_never_overwrites_existing_files() {
        let path = std::env::temp_dir().join(format!(
            "symphos-metrics-{}-{}.csv",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let capture = Capture::start(path.clone()).unwrap();
        assert!(Capture::start(path.clone()).is_err());
        for _ in 0..100 {
            assert!(
                capture
                    .sample("1,120,120,8,9,10,20,1,2,1,0,1,2,0,false,1920,1080,120,119.5,0,45,48000,0.1,0.2".into())
            );
        }
        drop(capture);
        let csv = std::fs::read_to_string(&path).unwrap();
        let rows: Vec<_> = csv.lines().collect();
        assert!(rows.len() > 1 && rows.len() <= 101);
        assert!(rows.iter().all(|row| row.split(',').count() == 26));
        #[cfg(target_os = "macos")]
        assert!(rows[1].split(',').nth(25).unwrap().parse::<u64>().unwrap() > 0);
        std::fs::remove_file(path).unwrap();
    }
}
