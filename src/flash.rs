// src/flash.rs
//
// Small wrappers around `dd` for flashing an ISO to a block device,
// plus a helper to "prepare for eject" by syncing and trying to
// power off the device via udisksctl.

use std::path::Path;
use std::process::Command;

/// Flash the given ISO image to the given device name (e.g. "sdb").
///
/// The device is addressed as `/dev/<device_name>`.
///
/// Returns:
///  - Ok(()) on success
///  - Err(String) with a human-readable message on failure
pub fn flash_iso_to_device(iso_path: &Path, device_name: &str) -> Result<(), String> {
    if !iso_path.exists() {
        return Err(format!("ISO file not found: {}", iso_path.display()));
    }

    let dev_path = format!("/dev/{device_name}");

    let mut cmd = Command::new("dd");
    cmd.arg(format!("if={}", iso_path.display()))
        .arg(format!("of={dev_path}"))
        .arg("bs=4M")
        .arg("conv=fsync");

    // Capture stdout/stderr so dd can't scribble over the TUI.
    let output = cmd
        .output()
        .map_err(|e| format!("Failed to start dd: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "dd exited with status {}: {}",
            output.status,
            stderr.trim()
        ));
    }

    Ok(())
}

/// Try to make the device safe to unplug:
///  - `sync` to flush caches
///  - `udisksctl power-off -b /dev/<device_name>`
///
/// If anything fails, we return Err(message) but DO NOT treat it as
/// a flash failure – we just log it.
pub fn safe_eject_device(device_name: &str) -> Result<(), String> {
    let dev_path = format!("/dev/{device_name}");

    // Best-effort sync.
    let _ = Command::new("sync").status();

    let status = Command::new("udisksctl")
        .arg("power-off")
        .arg("-b")
        .arg(&dev_path)
        .status();

    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("udisksctl power-off failed: {s}")),
        Err(e) => Err(format!("Failed to run udisksctl: {e}")),
    }
}
