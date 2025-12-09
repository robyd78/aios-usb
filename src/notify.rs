use std::process::Command;

/// Send a best-effort desktop notification about the flash result.
/// If `notify-send` is missing or fails, we silently ignore it.
pub fn notify_flash_result(ok: bool, summary: &str) {
    let title = if ok {
        "AIOS-USB: Flash complete"
    } else {
        "AIOS-USB: Flash FAILED"
    };

    let icon = if ok { "dialog-information" } else { "dialog-error" };

    // Best-effort; ignore errors.
    let _ = Command::new("notify-send")
        .arg("-i")
        .arg(icon)
        .arg(title)
        .arg(summary)
        .status();
}
