//! Optional process-scoped idle-sleep protection, independent of audio capture.
#[derive(Default)]
pub struct KeepAwake {
    requested: bool,
    lease: Option<Lease>,
    error: Option<String>,
}
impl KeepAwake {
    pub fn supported() -> bool {
        cfg!(target_os = "macos")
    }
    pub fn update(&mut self, requested: bool) {
        // Acquire/release on transitions, never on every rendered frame. A failed
        // request is retried when the user toggles the setting or restarts playback.
        if self.requested == requested {
            return;
        }
        self.requested = requested;
        self.lease = None;
        self.error = None;
        if requested {
            match Lease::acquire() {
                Ok(lease) => self.lease = Some(lease),
                Err(error) => {
                    crate::issues::record("Keep awake", &error);
                    self.error = Some(error);
                }
            }
        }
    }
    pub fn status(&self) -> &str {
        if let Some(error) = &self.error {
            error
        } else if self.lease.is_some() {
            "Keeping display and computer awake"
        } else {
            "Inactive · normal sleep settings apply"
        }
    }
}
struct Lease {
    #[cfg(target_os = "macos")]
    system: u32,
    #[cfg(target_os = "macos")]
    display: u32,
}
impl Lease {
    fn acquire() -> Result<Self, String> {
        #[cfg(target_os = "macos")]
        {
            let (mut system, mut display) = (0, 0);
            // SAFETY: native function writes both IDs on success and cleans up
            // partial acquisition on failure. This owner releases exactly once.
            let status = unsafe { symphos_power_acquire(&mut system, &mut display) };
            if status != 0 {
                return Err(format!("Keep awake unavailable (macOS code {status})"));
            }
            Ok(Self { system, display })
        }
        #[cfg(not(target_os = "macos"))]
        Err("Keep awake is currently available on macOS".into())
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        #[cfg(target_os = "macos")]
        // SAFETY: these assertion IDs belong exclusively to this live lease.
        unsafe {
            symphos_power_release(self.system, self.display);
        }
    }
}
#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn symphos_power_acquire(system: *mut u32, display: *mut u32) -> i32;
    fn symphos_power_release(system: u32, display: u32);
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    fn assertions() -> String {
        String::from_utf8(
            std::process::Command::new("pmset")
                .args(["-g", "assertions"])
                .output()
                .unwrap()
                .stdout,
        )
        .unwrap()
    }
    fn own_assertions() -> bool {
        assertions().lines().any(|line| {
            line.contains(&format!("pid {}(", std::process::id()))
                && line.contains("Symphos visualizer playback")
        })
    }
    #[test]
    #[ignore = "changes this test process's idle-sleep assertions; run explicitly on macOS"]
    fn native_assertions_are_idempotent_and_release_on_stop_and_drop() {
        let mut power = KeepAwake::default();
        power.update(true);
        assert!(power.lease.is_some(), "{}", power.status());
        let ids = (
            power.lease.as_ref().unwrap().system,
            power.lease.as_ref().unwrap().display,
        );
        power.update(true);
        assert_eq!(
            ids,
            (
                power.lease.as_ref().unwrap().system,
                power.lease.as_ref().unwrap().display
            )
        );
        assert!(own_assertions());
        power.update(false);
        assert!(power.lease.is_none());
        assert!(!own_assertions());
        power.update(true);
        drop(power);
        assert!(!own_assertions());
    }
}
