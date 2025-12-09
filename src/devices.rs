// src/devices.rs
//
// Device discovery & classification for aios-usb.
// - Runs `lsblk -J -o NAME,SIZE,TYPE,RM,MODEL,TRAN,MOUNTPOINT,LABEL,FSTYPE`
// - Keeps only TYPE="disk"
// - Classifies disks as:
//      SafeRemovable        -> USB stick / SD card (rm = true)
//      UsbExternalWarn      -> USB-attached disk (rm = false, tran=usb)
//      OtherInternal        -> non-USB, non-removable, not system disk
//      SystemDiskBlocked    -> disk that ultimately backs "/" (BLOCKED)
// - Also surfaces:
//      label      -> from disk or any child partition
//      encrypted  -> true if any child has an encrypted FSTYPE (e.g. crypto_LUKS)
//
// We never guess beyond what the kernel tells us. We just phrase it in human terms.

use serde::Deserialize;
use std::process::Command;

/// Safety classification for a disk device.
#[derive(Debug, Clone)]
pub enum DangerLevel {
    /// Classic removable media: USB stick, SD card, etc. (`rm = true`)
    SafeRemovable,
    /// USB-connected disk that is *not* marked removable.
    /// E.g. NVMe in an enclosure, external SSD, etc.
    /// We allow flashing, but show a warning.
    UsbExternalWarn,
    /// Non-USB, non-removable, not the system disk.
    /// e.g. a second internal SSD.
    OtherInternal,
    /// The disk backing the running OS (root filesystem). We never flash this.
    SystemDiskBlocked,
}

/// Flattened representation of a device for the TUI.
#[derive(Debug, Clone)]
pub struct UsbDevice {
    /// Short device name, e.g. "sdb", "nvme0n1".
    pub name: String,
    /// Size string, e.g. "64G", "238.5G".
    pub size: String,
    /// Model string, e.g. "SanDisk Ultra", "CT1000P2SSD8".
    pub model: String,
    /// Filesystem label (if any), e.g. "UBUNTU-SERV".
    pub label: Option<String>,
    /// True if any child/partition appears to be encrypted (e.g. crypto_LUKS).
    pub encrypted: bool,
    /// Safety classification.
    pub danger: DangerLevel,
}

impl UsbDevice {
    /// Human-friendly line shown in the list.
    pub fn display_name(&self) -> String {
        let mut base = format!("/dev/{}  {}  {}", self.name, self.size, self.model);

        if let Some(label) = &self.label {
            if !label.is_empty() {
                base.push_str(&format!("  (label: {label})"));
            }
        }

        if self.encrypted {
            base.push_str("  [ENCRYPTED]");
        }

        base
    }
}

/// Top-level lsblk JSON structure.
#[derive(Debug, Deserialize)]
struct LsblkOutput {
    #[serde(rename = "blockdevices")]
    block_devices: Vec<LsblkDevice>,
}

/// Single device entry from lsblk JSON (recursive).
#[derive(Debug, Deserialize)]
struct LsblkDevice {
    name: String,
    size: Option<String>,
    #[serde(rename = "type")]
    dev_type: String,
    rm: Option<bool>,         // "rm": true/false
    model: Option<String>,
    tran: Option<String>,     // "usb", "nvme", "sata", etc. (may be null)
    mountpoint: Option<String>,
    label: Option<String>,    // filesystem label (if any)
    fstype: Option<String>,   // filesystem type (ext4, crypto_LUKS, etc.)
    children: Option<Vec<LsblkDevice>>,
}

/// Discover and classify disks for the UI.
pub fn detect_devices() -> Vec<UsbDevice> {
    let output = match Command::new("lsblk")
        .args([
            "-J",
            "-o",
            "NAME,SIZE,TYPE,RM,MODEL,TRAN,MOUNTPOINT,LABEL,FSTYPE",
        ])
        .output()
    {
        Ok(out) => out,
        Err(err) => {
            eprintln!("[aios-usb] Failed to run lsblk: {err}");
            return Vec::new();
        }
    };

    if !output.status.success() {
        eprintln!(
            "[aios-usb] lsblk exited with non-zero status: {:?}",
            output.status
        );
        return Vec::new();
    }

    let json = match String::from_utf8(output.stdout) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("[aios-usb] lsblk output was not valid UTF-8: {err}");
            return Vec::new();
        }
    };

    let parsed: LsblkOutput = match serde_json::from_str(&json) {
        Ok(p) => p,
        Err(err) => {
            eprintln!("[aios-usb] Failed to parse lsblk JSON: {err}");
            return Vec::new();
        }
    };

    // Figure out which *disk* ultimately backs "/".
    let system_disk_name = find_root_disk(&parsed.block_devices);

    let mut devices = Vec::new();

    for dev in &parsed.block_devices {
        // Ignore loop devices and anything that isn't a whole disk.
        if dev.dev_type != "disk" {
            continue;
        }

        let danger = classify_disk(dev, system_disk_name.as_deref());

        let name = dev.name.clone();
        let size = dev.size.clone().unwrap_or_else(|| "?".into());
        let model = dev.model.clone().unwrap_or_else(|| "Unknown".into());
        let label = gather_disk_label(dev);
        let encrypted = disk_is_encrypted(dev);

        devices.push(UsbDevice {
            name,
            size,
            model,
            label,
            encrypted,
            danger,
        });
    }

    devices
}

/// Heuristic:
///  - If this disk backs "/"                      -> SystemDiskBlocked
///  - Else if rm == true                         -> SafeRemovable (USB stick etc.)
///  - Else if tran == "usb"                      -> UsbExternalWarn (external USB disk)
///  - Else                                       -> OtherInternal
///
/// We *don't* claim to know if a given disk has an OS on it.
/// We just surface removable flag + transport and let the user decide.
fn classify_disk(dev: &LsblkDevice, system_disk_name: Option<&str>) -> DangerLevel {
    if let Some(sys) = system_disk_name {
        if dev.name == sys {
            return DangerLevel::SystemDiskBlocked;
        }
    }

    let removable = dev.rm.unwrap_or(false);
    let is_usb = matches!(dev.tran.as_deref(), Some("usb"));

    if removable {
        DangerLevel::SafeRemovable
    } else if is_usb {
        DangerLevel::UsbExternalWarn
    } else {
        DangerLevel::OtherInternal
    }
}

/// Find a human-friendly label for this disk:
///  - Prefer the disk's own LABEL if present.
///  - Otherwise, search children recursively and return the first non-empty label.
fn gather_disk_label(dev: &LsblkDevice) -> Option<String> {
    if let Some(label) = &dev.label {
        if !label.is_empty() {
            return Some(label.clone());
        }
    }

    if let Some(children) = &dev.children {
        for child in children {
            if let Some(child_label) = gather_disk_label(child) {
                return Some(child_label);
            }
        }
    }

    None
}

/// Returns true if this disk looks encrypted:
///  - If this node or any child has FSTYPE containing "luks" or equal to "crypto_LUKS".
fn disk_is_encrypted(dev: &LsblkDevice) -> bool {
    if let Some(fs) = &dev.fstype {
        let lower = fs.to_lowercase();
        if lower.contains("luks") || lower == "crypto_luks" {
            return true;
        }
    }

    if let Some(children) = &dev.children {
        for child in children {
            if disk_is_encrypted(child) {
                return true;
            }
        }
    }

    false
}

/// Walk the lsblk tree to find which *disk* ultimately backs "/".
fn find_root_disk(devs: &[LsblkDevice]) -> Option<String> {
    for dev in devs {
        if let Some(name) = find_root_disk_recursive(dev, None) {
            return Some(name);
        }
    }
    None
}

/// Recursive helper:
///  - `current_disk` carries the name of the nearest ancestor of type "disk"
///  - when we see mountpoint "/", we return that disk name
fn find_root_disk_recursive(dev: &LsblkDevice, current_disk: Option<&str>) -> Option<String> {
    let this_disk = if dev.dev_type == "disk" {
        Some(dev.name.as_str())
    } else {
        current_disk
    };

    if let Some(mp) = &dev.mountpoint {
        if mp == "/" {
            return this_disk.map(|s| s.to_string());
        }
    }

    if let Some(children) = &dev.children {
        for child in children {
            if let Some(found) = find_root_disk_recursive(child, this_disk) {
                return Some(found);
            }
        }
    }

    None
}
