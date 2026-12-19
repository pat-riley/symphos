//! Device enumeration and capture ownership on the CoreAudio control worker.
use super::{CallbackData, SampleCallback, samples};
use crate::analysis::{AnalysisRuntime, AnalysisSettings};
use crate::audio::{HardwareDevice, HardwareInput, HardwareStreams};
use arc_swap::ArcSwap;
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::{CStr, CString, c_char, c_void},
    sync::{Arc, Mutex, atomic::AtomicU64},
    time::{Duration, Instant},
};

unsafe extern "C" {
    fn symphos_input_devices(
        callback: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, u32),
        context: *mut c_void,
    );
    fn symphos_input_create(
        uid: *const c_char,
        left: u32,
        right: u32,
        callback: SampleCallback,
        context: *mut c_void,
        result: *mut *mut c_void,
        rate: *mut u32,
        error: *mut c_char,
        error_size: u32,
    ) -> i32;
    fn symphos_input_start(capture: *mut c_void) -> i32;
    fn symphos_input_destroy(capture: *mut c_void) -> i32;
    fn symphos_input_changed(capture: *mut c_void) -> bool;
}

fn discover() -> Vec<HardwareDevice> {
    // The native enumerator invokes this synchronously with temporary C strings.
    unsafe extern "C" fn append(
        context: *mut c_void,
        uid: *const c_char,
        name: *const c_char,
        channels: u32,
    ) {
        let devices = unsafe { &mut *context.cast::<Vec<HardwareDevice>>() };
        let (uid, name) = unsafe { (CStr::from_ptr(uid), CStr::from_ptr(name)) };
        devices.push(HardwareDevice {
            uid: uid.to_string_lossy().into_owned(),
            name: name.to_string_lossy().into_owned(),
            channels: channels.min(1024),
        });
    }
    let mut devices: Vec<HardwareDevice> = Vec::new();
    unsafe { symphos_input_devices(append, (&mut devices as *mut Vec<HardwareDevice>).cast()) };
    devices.sort_by(|a, b| a.name.cmp(&b.name).then(a.uid.cmp(&b.uid)));
    devices
}

struct Capture {
    native: *mut c_void,
    data: Option<Box<CallbackData>>,
    analysis: AnalysisRuntime,
}
impl Capture {
    fn open(input: &HardwareInput, settings: Arc<Mutex<AnalysisSettings>>) -> Result<Self, String> {
        let (producer, consumer) = rtrb::RingBuffer::new(65_536);
        let dropped = Arc::new(AtomicU64::new(0));
        let mut data = Box::new(CallbackData {
            producer,
            dropped: dropped.clone(),
            received: Arc::new(AtomicU64::new(0)),
        });
        let uid = CString::new(input.device.as_bytes()).map_err(|_| "Invalid device UID")?;
        let mut native = std::ptr::null_mut();
        let mut rate = 0;
        let mut error = [0 as c_char; 512];
        let result = unsafe {
            symphos_input_create(
                uid.as_ptr(),
                input.left,
                input.right,
                samples,
                (&mut *data as *mut CallbackData).cast(),
                &mut native,
                &mut rate,
                error.as_mut_ptr(),
                error.len() as u32,
            )
        };
        if result != 0 {
            if unsafe { symphos_input_destroy(native) } != 0 {
                let _ = Box::leak(data);
            }
            return Err(unsafe { CStr::from_ptr(error.as_ptr()) }
                .to_string_lossy()
                .into_owned());
        }
        let capture = Self {
            native,
            data: Some(data),
            analysis: AnalysisRuntime::start_interface(consumer, rate, dropped, settings),
        };
        let result = unsafe { symphos_input_start(native) };
        if result != 0 {
            return Err(format!(
                "Could not start interface input (Core Audio status {result})"
            ));
        }
        Ok(capture)
    }
}
impl Drop for Capture {
    fn drop(&mut self) {
        if unsafe { symphos_input_destroy(self.native) } != 0
            && let Some(data) = self.data.take()
        {
            let _ = Box::leak(data);
            log::error!("Could not detach CoreAudio interface callback; retained callback state");
        }
    }
}

#[derive(Default)]
pub(super) struct Manager {
    requested: BTreeSet<HardwareInput>,
    captures: BTreeMap<HardwareInput, Capture>,
    retry: BTreeMap<HardwareInput, Instant>,
    errors: BTreeMap<HardwareInput, String>,
    pub devices: Arc<ArcSwap<Vec<HardwareDevice>>>,
    pub streams: Arc<ArcSwap<HardwareStreams>>,
    last_scan: Option<Instant>,
}
impl Manager {
    pub fn new(
        devices: Arc<ArcSwap<Vec<HardwareDevice>>>,
        streams: Arc<ArcSwap<HardwareStreams>>,
    ) -> Self {
        Self {
            devices,
            streams,
            ..Default::default()
        }
    }

    pub fn request(&mut self, inputs: BTreeSet<HardwareInput>) {
        self.requested = inputs;
        self.last_scan = None;
        self.retry.retain(|input, _| self.requested.contains(input));
        self.errors
            .retain(|input, _| self.requested.contains(input));
    }
    pub fn poll(&mut self, settings: &Arc<Mutex<AnalysisSettings>>) {
        let now = Instant::now();
        if self
            .last_scan
            .is_some_and(|scan| now - scan < Duration::from_secs(1))
        {
            return;
        }
        self.last_scan = Some(now);
        let devices = discover();
        let available = |input: &HardwareInput| {
            devices
                .iter()
                .any(|d| d.uid == input.device && d.channels > input.left.max(input.right))
        };
        let old_count = self.captures.len();
        self.captures.retain(|input, capture| {
            self.requested.contains(input)
                && available(input)
                && !unsafe { symphos_input_changed(capture.native) }
        });
        let mut changed = self.captures.len() != old_count;
        for input in self.requested.iter().filter(|input| available(input)) {
            if self.captures.contains_key(input) || self.retry.get(input).is_some_and(|t| *t > now)
            {
                continue;
            }
            match Capture::open(input, settings.clone()) {
                Ok(capture) => {
                    self.captures.insert(input.clone(), capture);
                    self.errors.remove(input);
                    self.retry.remove(input);
                    changed = true;
                }
                Err(error) => {
                    if self.errors.get(input) != Some(&error) {
                        log::warn!("Interface input: {error}");
                        crate::issues::record("Audio interface", &error);
                        self.errors.insert(input.clone(), error);
                    }
                    self.retry
                        .insert(input.clone(), now + Duration::from_secs(3));
                }
            }
        }
        if changed {
            self.streams.store(Arc::new(
                self.captures
                    .iter()
                    .map(|(input, capture)| (input.clone(), capture.analysis.snapshot.clone()))
                    .collect(),
            ));
        }
        if *self.devices.load_full() != devices {
            self.devices.store(Arc::new(devices));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires the native CoreAudio device service"]
    fn enumerate_audio_interface_inputs() {
        let devices = discover();
        let mut ids = BTreeSet::new();
        for device in devices {
            assert!(!device.uid.is_empty());
            assert!(!device.name.is_empty());
            assert!(device.channels > 0);
            assert!(ids.insert(device.uid.clone()));
            eprintln!("{}: {} input channels", device.name, device.channels);
        }
    }
}
