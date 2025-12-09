use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Frame,
};

use crate::app::{App, Screen};
use crate::devices::DangerLevel;

/// Main entry point called from main.rs
pub fn draw(frame: &mut Frame, app: &App) {
    match app.screen {
        Screen::IsoPicker => draw_iso_picker(frame, app),
        Screen::DevicePicker => draw_device_picker(frame, app),
        Screen::Confirm => draw_confirm_screen(frame, app),
        Screen::Flashing => draw_flashing_screen(frame, app),
        Screen::Done => draw_done_screen(frame, app),
    }
}

/// Draw the ISO selection screen.
fn draw_iso_picker(frame: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints(
            [
                Constraint::Length(3), // header
                Constraint::Min(5),    // list
                Constraint::Length(3), // footer
            ]
            .as_ref(),
        )
        .split(frame.area());

    let header = Paragraph::new("AIOS-USB — Select ISO image (↑/↓, Enter, q to quit)")
        .style(Style::default().fg(Color::Cyan))
        .block(Block::default().borders(Borders::ALL).title("AIOS-USB"));
    frame.render_widget(header, chunks[0]);

    let items: Vec<ListItem> = if app.isos.is_empty() {
        vec![ListItem::new("No ISO files found in ~/Downloads")]
    } else {
        app.isos
            .iter()
            .enumerate()
            .map(|(i, iso)| {
                let is_selected = app.selected_iso_idx == Some(i);
                let text = iso.display_name();
                let style = if is_selected {
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };
                ListItem::new(Span::raw(text)).style(style)
            })
            .collect()
    };

    let list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title("ISO images"));

    frame.render_widget(list, chunks[1]);

    let footer_text = Line::from(vec![
        Span::styled("↑/↓", Style::default().fg(Color::Yellow)),
        Span::raw(" = move, "),
        Span::styled("Enter", Style::default().fg(Color::Yellow)),
        Span::raw(" = choose ISO, "),
        Span::styled("q", Style::default().fg(Color::Yellow)),
        Span::raw(" = quit."),
    ]);

    let footer = Paragraph::new(footer_text)
        .style(Style::default().fg(Color::Gray))
        .block(Block::default().borders(Borders::ALL).title("Help"));

    frame.render_widget(footer, chunks[2]);
}

/// Draw the device selection screen.
fn draw_device_picker(frame: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints(
            [
                Constraint::Length(3), // header
                Constraint::Min(5),    // devices
                Constraint::Length(3), // footer/help
            ]
            .as_ref(),
        )
        .split(frame.area());

    let iso_info = if let Some(iso) = &app.selected_iso {
        format!(" (ISO: {})", iso.display())
    } else {
        " (no ISO selected)".to_string()
    };

    // Header
    let header = Paragraph::new(format!(
        "AIOS-USB — Select target device{} (↑/↓, Enter, q to quit)",
        iso_info
    ))
    .style(Style::default().fg(Color::Cyan))
    .block(Block::default().borders(Borders::ALL).title("AIOS-USB"));
    frame.render_widget(header, chunks[0]);

    // Device list items
    let items: Vec<ListItem> = app
        .devices
        .iter()
        .enumerate()
        .map(|(i, dev)| {
            let is_selected = app.selected_device == Some(i);

            let base_text = dev.display_name();

            let (fg, label) = match dev.danger {
                DangerLevel::SafeRemovable => (Color::Green, "USB STICK (SAFE TARGET)"),
                DangerLevel::UsbExternalWarn => (Color::Yellow, "USB DRIVE (UNKNOWN CONTENT)"),
                DangerLevel::OtherInternal => (Color::Yellow, "NON-USB DISK (HIGH RISK)"),
                DangerLevel::SystemDiskBlocked => (Color::Red, "SYSTEM DISK (BLOCKED)"),
            };

            let line = Line::from(vec![
                Span::styled(base_text, Style::default().fg(fg)),
                Span::raw("  "),
                Span::styled(
                    format!("[{}]", label),
                    Style::default()
                        .fg(fg)
                        .add_modifier(Modifier::BOLD),
                ),
            ]);

            let style = if is_selected {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };

            ListItem::new(line).style(style)
        })
        .collect();

    let devices_list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title("Devices"));

    frame.render_widget(devices_list, chunks[1]);

    // Footer / help text
    let footer_text = Line::from(vec![
        Span::raw("Use "),
        Span::styled("↑/↓", Style::default().fg(Color::Yellow)),
        Span::raw(" to move, "),
        Span::styled("Enter", Style::default().fg(Color::Yellow)),
        Span::raw(" to select, "),
        Span::styled("q", Style::default().fg(Color::Yellow)),
        Span::raw(" to quit."),
    ]);

    let footer = Paragraph::new(footer_text)
        .style(Style::default().fg(Color::Gray))
        .block(Block::default().borders(Borders::ALL).title("Help"));

    frame.render_widget(footer, chunks[2]);
}

/// Draw the confirmation screen shown after selecting a device.
fn draw_confirm_screen(frame: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints(
            [
                Constraint::Length(3), // header
                Constraint::Min(5),    // body
                Constraint::Length(3), // footer/help
            ]
            .as_ref(),
        )
        .split(frame.area());

    let header = Paragraph::new("AIOS-USB — Confirm target device")
        .style(Style::default().fg(Color::Cyan))
        .block(Block::default().borders(Borders::ALL).title("AIOS-USB"));
    frame.render_widget(header, chunks[0]);

    let body_text = if let Some(idx) = app.selected_device {
        if let Some(dev) = app.devices.get(idx) {
            let (fg, warning_line) = match dev.danger {
                DangerLevel::SafeRemovable => (
                    Color::Green,
                    "This looks like a USB stick / removable media.",
                ),
                DangerLevel::UsbExternalWarn => (
                    Color::Yellow,
                    "USB disk with unknown contents. Flashing will erase ALL data.",
                ),
                DangerLevel::OtherInternal => (
                    Color::Yellow,
                    "Non-USB disk. Treat as HIGH RISK. Flashing will erase ALL data.",
                ),
                DangerLevel::SystemDiskBlocked => (
                    Color::Red,
                    "SYSTEM DISK (BLOCKED) — you should not see this here.",
                ),
            };

            let mut lines: Vec<Line> = Vec::new();

            lines.push(Line::from(vec![
                Span::styled("Target device: ", Style::default().add_modifier(Modifier::BOLD)),
                Span::raw(format!("/dev/{}", dev.name)),
            ]));
            lines.push(Line::from(format!("Size:  {}", dev.size)));
            lines.push(Line::from(format!("Model: {}", dev.model)));

            if let Some(label) = &dev.label {
                if !label.is_empty() {
                    lines.push(Line::from(format!("Label: {}", label)));
                }
            }

            if dev.encrypted {
                lines.push(Line::from(
                    "Detected encrypted filesystem on this device or its partitions.",
                ));
            }

            if let Some(iso) = &app.selected_iso {
                lines.push(Line::from(""));
                lines.push(Line::from(vec![
                    Span::styled("ISO image: ", Style::default().add_modifier(Modifier::BOLD)),
                    Span::raw(iso.display().to_string()),
                ]));
            }

            lines.push(Line::from("")); // blank line
            lines.push(Line::from(Span::styled(
                warning_line,
                Style::default()
                    .fg(fg)
                    .add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(""));
            lines.push(Line::from(
                "Press Enter to CONFIRM and start flashing with dd (this will ERASE the device).",
            ));
            lines.push(Line::from("Press Esc to go back to the device list."));

            lines
        } else {
            vec![Line::from("No device selected.")]
        }
    } else {
        vec![Line::from("No device selected.")]
    };

    let body = Paragraph::new(body_text)
        .style(Style::default())
        .block(Block::default().borders(Borders::ALL).title("Confirmation"));

    frame.render_widget(body, chunks[1]);

    let footer_text = Line::from(vec![
        Span::styled("Enter", Style::default().fg(Color::Yellow)),
        Span::raw(" = confirm, "),
        Span::styled("Esc", Style::default().fg(Color::Yellow)),
        Span::raw(" = back, "),
        Span::styled("q", Style::default().fg(Color::Yellow)),
        Span::raw(" = quit."),
    ]);

    let footer = Paragraph::new(footer_text)
        .style(Style::default().fg(Color::Gray))
        .block(Block::default().borders(Borders::ALL).title("Help"));

    frame.render_widget(footer, chunks[2]);
}

/// Draw the flashing screen with an indeterminate progress bar + spinner.
fn draw_flashing_screen(frame: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints(
            [
                Constraint::Length(3), // header
                Constraint::Min(5),    // body
                Constraint::Length(3), // footer
            ]
            .as_ref(),
        )
        .split(frame.area());

    let header = Paragraph::new("AIOS-USB — Flashing in progress")
        .style(Style::default().fg(Color::Cyan))
        .block(Block::default().borders(Borders::ALL).title("AIOS-USB"));
    frame.render_widget(header, chunks[0]);

    // Spinner & faux progress bar.
    let spinner_frames = ["⠁", "⠃", "⠇", "⠧", "⠷", "⠿", "⠷", "⠧", "⠇", "⠃"];
    let spinner = spinner_frames[(app.flash_anim_tick as usize) % spinner_frames.len()];

    let bar_width: usize = 40;
    let pos = (app.flash_anim_tick as usize) % bar_width;
    let mut bar = String::new();
    for i in 0..bar_width {
        if i == pos {
            bar.push('█');
        } else {
            bar.push('░');
        }
    }

    let mut lines = Vec::new();
    lines.push(Line::from(Span::styled(
        format!("Flashing…  {}", spinner),
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(""));
    lines.push(Line::from(bar));
    lines.push(Line::from(""));
    lines.push(Line::from(
        "Please wait. This may take several minutes for large images.",
    ));
    lines.push(Line::from(
        "Do NOT remove the USB device or power off the machine.",
    ));

    let body = Paragraph::new(lines)
        .style(Style::default())
        .block(Block::default().borders(Borders::ALL).title("Flashing"));

    frame.render_widget(body, chunks[1]);

    let footer_text = Line::from(vec![
        Span::raw("Flashing is running in the background. "),
        Span::styled(
            "Wait for the DONE screen.",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ),
    ]);

    let footer = Paragraph::new(footer_text)
        .style(Style::default().fg(Color::Gray))
        .block(Block::default().borders(Borders::ALL).title("Help"));

    frame.render_widget(footer, chunks[2]);
}

/// Draw the final "Done" screen after flashing.
fn draw_done_screen(frame: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints(
            [
                Constraint::Length(3), // header
                Constraint::Min(5),    // body
                Constraint::Length(3), // footer
            ]
            .as_ref(),
        )
        .split(frame.area());

    let header = Paragraph::new("AIOS-USB — Flash result")
        .style(Style::default().fg(Color::Cyan))
        .block(Block::default().borders(Borders::ALL).title("AIOS-USB"));
    frame.render_widget(header, chunks[0]);

    let (title_line, detail_lines): (Line, Vec<Line>) = match app.last_flash_ok {
        Some(true) => {
            let title = Line::from(Span::styled(
                "✅ Flash completed successfully!",
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            ));

            let mut details = Vec::new();
            if let Some(summary) = &app.last_flash_summary {
                details.push(Line::from(format!("Image → device: {summary}")));
            }
            details.push(Line::from(
                "Your USB should now be ready to boot your system.",
            ));
            details.push(Line::from(
                "If eject support is available, the drive was powered off and is safe to unplug.",
            ));
            details.push(Line::from(""));

            (title, details)
        }
        Some(false) => {
            let title = Line::from(Span::styled(
                "❌ Flash FAILED",
                Style::default()
                    .fg(Color::Red)
                    .add_modifier(Modifier::BOLD),
            ));

            let mut details = Vec::new();
            if let Some(summary) = &app.last_flash_summary {
                details.push(Line::from(format!("Reason: {summary}")));
            }
            details.push(Line::from(""));
            details.push(Line::from(
                "Check the ISO path, device, and permissions, then try again.",
            ));

            (title, details)
        }
        None => {
            let title = Line::from("No flash has been performed yet.");
            let details = vec![Line::from(
                "This screen should only appear after a flash attempt.",
            )];
            (title, details)
        }
    };

    let mut lines = Vec::new();
    lines.push(title_line);
    lines.push(Line::from(""));
    lines.extend(detail_lines);
    lines.push(Line::from(""));
    lines.push(Line::from("Press q (or Enter/Esc) to quit."));

    let body = Paragraph::new(lines)
        .style(Style::default())
        .block(Block::default().borders(Borders::ALL).title("Done"));

    frame.render_widget(body, chunks[1]);

    let footer_text = Line::from(vec![
        Span::styled("q / Enter / Esc", Style::default().fg(Color::Yellow)),
        Span::raw(" = quit."),
    ]);

    let footer = Paragraph::new(footer_text)
        .style(Style::default().fg(Color::Gray))
        .block(Block::default().borders(Borders::ALL).title("Help"));

    frame.render_widget(footer, chunks[2]);
}
