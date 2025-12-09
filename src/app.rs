// src/app.rs
//
// Core application state + screen transitions for aios-usb.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

use crate::devices::{DangerLevel, UsbDevice};
use crate::flash::{flash_iso_to_device, safe_eject_device};
use crate::iso::{detect_isos, IsoEntry};
use crate::notify::notify_flash_result;

/// Which high-level screen the UI is showing.
#[derive(Debug, Clone, Copy)]
pub enum Screen {
    IsoPicker,
    DevicePicker,
    Confirm,
    Flashing,
    Done,
}

/// Result of a flashing job, shared between worker thread and UI.
#[derive(Debug, Clone)]
pub struct FlashResult {
    pub done: bool,
    pub ok: bool,
    pub summary: String,
}

/// Global app state shared between UI + event loop.
pub struct App {
    pub screen: Screen,

    // Devices
    pub devices: Vec<UsbDevice>,
    pub selected_device: Option<usize>,

    // ISO selection
    pub isos: Vec<IsoEntry>,
    pub selected_iso_idx: Option<usize>,
    pub selected_iso: Option<PathBuf>,

    // Logs
    pub log: Vec<String>,
    pub should_quit: bool,

    // Last flash result (for Done screen)
    pub last_flash_ok: Option<bool>,
    pub last_flash_summary: Option<String>,

    // Flashing state (for Flashing screen)
    pub flash_result: Option<Arc<Mutex<FlashResult>>>,
    pub flash_anim_tick: u64,
}

impl App {
    /// Construct a new App with the given device list.
    pub fn new(devices: Vec<UsbDevice>) -> Self {
        let isos = detect_isos();
        let selected_iso_idx = if isos.is_empty() { None } else { Some(0) };

        Self {
            screen: Screen::DevicePicker, // may be changed to IsoPicker in main.rs
            devices,
            selected_device: None,
            isos,
            selected_iso_idx,
            selected_iso: None,
            log: Vec::new(),
            should_quit: false,
            last_flash_ok: None,
            last_flash_summary: None,
            flash_result: None,
            flash_anim_tick: 0,
        }
    }

    // ---------- ISO selection ----------

    pub fn next_iso(&mut self) {
        if self.isos.is_empty() {
            return;
        }
        let idx = self.selected_iso_idx.unwrap_or(0);
        let next = (idx + 1) % self.isos.len();
        self.selected_iso_idx = Some(next);
    }

    pub fn prev_iso(&mut self) {
        if self.isos.is_empty() {
            return;
        }
        let idx = self.selected_iso_idx.unwrap_or(0);
        let next = if idx == 0 {
            self.isos.len() - 1
        } else {
            idx - 1
        };
        self.selected_iso_idx = Some(next);
    }

    /// Apply the currently highlighted ISO to `selected_iso` and move to device picker.
    pub fn choose_iso(&mut self) {
        if let Some(idx) = self.selected_iso_idx {
            if let Some(entry) = self.isos.get(idx) {
                self.selected_iso = Some(entry.path.clone());
                self.log
                    .push(format!("Selected ISO: {}", entry.path.display()));
                self.screen = Screen::DevicePicker;
            }
        }
    }

    // ---------- Device selection ----------

    /// Move selection down in the device list (wraps around).
    pub fn next_device(&mut self) {
        if self.devices.is_empty() {
            return;
        }
        let idx = self.selected_device.unwrap_or(0);
        let next = (idx + 1) % self.devices.len();
        self.selected_device = Some(next);
    }

    /// Move selection up in the device list (wraps around).
    pub fn prev_device(&mut self) {
        if self.devices.is_empty() {
            return;
        }
        let idx = self.selected_device.unwrap_or(0);
        let next = if idx == 0 {
            self.devices.len() - 1
        } else {
            idx - 1
        };
        self.selected_device = Some(next);
    }

    /// Handle Enter on the device picker:
    ///  - If system disk -> refuse and log a warning (stay on DevicePicker)
    ///  - Otherwise      -> go to Confirm screen for this device
    pub fn select_device(&mut self) {
        if let Some(idx) = self.selected_device {
            if let Some(dev) = self.devices.get(idx) {
                match dev.danger {
                    DangerLevel::SystemDiskBlocked => {
                        self.log.push(format!(
                            "Refusing to flash system disk: /dev/{} is blocked for safety.",
                            dev.name
                        ));
                    }
                    _ => {
                        self.log.push(format!(
                            "Selected target device: /dev/{}",
                            dev.name
                        ));
                        self.screen = Screen::Confirm;
                    }
                }
            }
        }
    }

    // ---------- Flashing / Confirm ----------

    /// Handle "confirm" action on the Confirm screen.
    ///
    /// Behaviour:
    ///  - Requires an ISO path (either via CLI or ISO picker).
    ///  - Spawns a worker thread that runs `dd` + safe eject.
    ///  - UI switches to Flashing screen with animated progress.
    ///  - When the worker finishes, we transition to Done screen.
    pub fn confirm_flash(&mut self) {
        let idx = match self.selected_device {
            Some(i) => i,
            None => {
                self.log
                    .push("No device selected; cannot start flash.".into());
                return;
            }
        };

        let dev = match self.devices.get(idx) {
            Some(d) => d.clone(),
            None => {
                self.log
                    .push("Selected device index out of range; cannot start flash.".into());
                return;
            }
        };

        // Extra paranoia: never flash system disk, even if we somehow got here.
        if let DangerLevel::SystemDiskBlocked = dev.danger {
            self.log.push(format!(
                "Safety check: refusing to flash system disk /dev/{}.",
                dev.name
            ));
            self.screen = Screen::DevicePicker;
            return;
        }

        let iso_path = match &self.selected_iso {
    Some(p) => p.clone(),
    None => {
        self.log.push(
            "No ISO selected. Choose one first, or run: aios-usb /path/to/image.iso".into(),
        );
        return;
    }
};


        // If we still have no ISO (because branch above couldn't fix it), bail.
       

        self.log.push(format!(
            "Starting flash: {} -> /dev/{}",
            iso_path.display(),
            dev.name
        ));

        // Reset last flash info.
        self.last_flash_ok = None;
        self.last_flash_summary = None;

        // Create shared FlashResult for worker + UI.
        let shared = Arc::new(Mutex::new(FlashResult {
            done: false,
            ok: false,
            summary: String::new(),
        }));

        self.flash_result = Some(shared.clone());
        self.flash_anim_tick = 0;
        self.screen = Screen::Flashing;

        // Spawn worker thread.
        thread::spawn(move || {
            let mut ok = false;
            let mut summary = String::new();

            match flash_iso_to_device(&iso_path, &dev.name) {
                Ok(()) => {
                    ok = true;
                    summary = format!("{} → /dev/{}", iso_path.display(), dev.name);

                    // Best-effort safe eject.
                    match safe_eject_device(&dev.name) {
                        Ok(()) => {
                            summary
                                .push_str("\nDevice powered off; it should now be safe to unplug.");
                        }
                        Err(err) => {
                            summary.push_str(&format!(
                                "\nNote: could not fully prepare for eject: {}",
                                err
                            ));
                        }
                    }
                }
                Err(err) => {
                    ok = false;
                    summary = err;
                }
            }

            if let Ok(mut res) = shared.lock() {
                res.done = true;
                res.ok = ok;
                res.summary = summary;
            }
        });
    }

    /// Handle "cancel" from the Confirm screen (go back to device list).
    pub fn cancel_confirm(&mut self) {
        self.log.push("Cancelled flash; returning to device list.".into());
        self.screen = Screen::DevicePicker;
    }

    /// Called from the main loop while on Flashing screen.
    /// Advances animation and checks if the worker finished.
    pub fn tick_flashing(&mut self) {
    self.flash_anim_tick = self.flash_anim_tick.wrapping_add(1);

    // Take a clone of the Arc so we don't fight the borrow checker.
    let shared_opt = self.flash_result.clone();

    if let Some(shared) = shared_opt {
        let done_result = {
            // Scope the lock so the guard is dropped before we touch self.flash_result.
            if let Ok(res) = shared.lock() {
                if res.done {
                    Some((res.ok, res.summary.clone()))
                } else {
                    None
                }
            } else {
                None
            }
        };

        if let Some((ok, summary)) = done_result {
    self.last_flash_ok = Some(ok);
    self.last_flash_summary = Some(summary.clone());

    // 🔔 New: send desktop notification (best-effort)
    notify_flash_result(ok, &summary);

    self.screen = Screen::Done;
    self.flash_result = None;
}

    }
}
}