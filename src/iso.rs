// src/iso.rs

use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct IsoEntry {
    pub name: String,
    pub path: PathBuf,
}

impl IsoEntry {
    /// Nice label for the UI list (just the filename).
    pub fn display_name(&self) -> String {
        self.name.clone()
    }
}

/// Detect available ISO files in a few obvious places.
///
/// We scan (in order):
///  - XDG downloads dir (if set)
///  - /home/robert/Downloads
///  - /home/robert/Download
///  - current working directory
pub fn detect_isos() -> Vec<IsoEntry> {
    let mut result = Vec::new();
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Some(d) = dirs::download_dir() {
        candidates.push(d);
    }

    // Hard-wire your usual spots
    candidates.push(PathBuf::from("/home/robert/Downloads"));
    candidates.push(PathBuf::from("/home/robert/Download"));

    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd);
    }

    // De-dupe in case some resolve to the same path
    candidates.sort();
    candidates.dedup();

    for dir in candidates {
        if !dir.is_dir() {
            continue;
        }

        // Debug so we can see where we're actually looking.
        println!("[aios-usb] scanning dir: {}", dir.display());

        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                        if ext.eq_ignore_ascii_case("iso") {
                            let name = path
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_string();
                            result.push(IsoEntry { name, path });
                        }
                    }
                }
            }
        }
    }

    result
}
