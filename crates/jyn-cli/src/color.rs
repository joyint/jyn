// Copyright (c) 2026 Joydev GmbH (joydev.com)
// SPDX-License-Identifier: MIT

//! Minimal color and layout helpers, mirroring `joy-cli::color`. NO_COLOR and
//! non-TTY disable color; `--color` on the root command overrides.

use std::io::IsTerminal;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum ColorChoice {
    Auto,
    Always,
    Never,
}

static ENABLED: OnceLock<bool> = OnceLock::new();

pub fn init(choice: ColorChoice) {
    let enabled = match choice {
        ColorChoice::Always => true,
        ColorChoice::Never => false,
        ColorChoice::Auto => {
            if std::env::var_os("NO_COLOR").is_some() {
                false
            } else {
                std::io::stdout().is_terminal()
            }
        }
    };
    let _ = ENABLED.set(enabled);
}

fn is_enabled() -> bool {
    *ENABLED.get_or_init(|| {
        if std::env::var_os("NO_COLOR").is_some() {
            return false;
        }
        std::io::stdout().is_terminal()
    })
}

// Same palette as joy-cli.
const RESET: &str = "\x1b[0m";
const SECONDARY: &str = "\x1b[32m"; // ID, labels, chrome
const SUCCESS: &str = "\x1b[38;5;10m"; // check marks, done messages
const DANGER: &str = "\x1b[31m"; // errors, removal

fn wrap(code: &str, text: &str) -> String {
    if is_enabled() {
        format!("{code}{text}{RESET}")
    } else {
        text.to_string()
    }
}

fn wrap2(code1: &str, code2: &str, text: &str) -> String {
    if is_enabled() {
        format!("{code1}{code2}{text}{RESET}")
    } else {
        text.to_string()
    }
}

const BOLD: &str = "\x1b[1m";
const INACTIVE: &str = "\x1b[38;5;8m";

/// Dim grey, for low priority and other de-emphasised text.
pub fn inactive(text: &str) -> String {
    wrap(INACTIVE, text)
}

/// Bold red, for critical and extreme priority.
pub fn danger_bold(text: &str) -> String {
    wrap2(BOLD, DANGER, text)
}

const STRIKETHROUGH: &str = "\x1b[9m";
const FAINT: &str = "\x1b[2m";

/// Strikethrough and dim, for closed task rows.
pub fn strikethrough_dim(text: &str) -> String {
    wrap2(STRIKETHROUGH, INACTIVE, text)
}

/// Strikethrough and faint, for archived task rows (visible only with --all).
pub fn strikethrough_faint(text: &str) -> String {
    wrap2(STRIKETHROUGH, FAINT, text)
}

/// Secondary color, for IDs and structural chrome (header, separators, footer).
pub fn label(text: &str) -> String {
    wrap(SECONDARY, text)
}

pub fn id(text: &str) -> String {
    wrap(SECONDARY, text)
}

/// Green, for "added" and "removed" status words.
pub fn success(text: &str) -> String {
    wrap(SUCCESS, text)
}

/// Red, reserved for error contexts and overdue due dates.
pub fn danger(text: &str) -> String {
    wrap(DANGER, text)
}

/// Yellow, for due-today highlights.
pub fn warning(text: &str) -> String {
    wrap("\x1b[33m", text)
}

/// Cyan, for tag chips.
pub fn info(text: &str) -> String {
    wrap("\x1b[36m", text)
}

/// Checks the COLUMNS environment variable first (makes tests deterministic),
/// then the OS-reported size of the current terminal, then 80 columns.
pub fn terminal_width() -> usize {
    if let Some(w) = std::env::var("COLUMNS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&w| w > 0)
    {
        return w;
    }
    if let Some((terminal_size::Width(w), _)) = terminal_size::terminal_size() {
        return w as usize;
    }
    80
}

pub fn separator(width: usize) -> String {
    label(&"-".repeat(width))
}

/// Separator, header row, separator.
pub fn header(columns: &[(&str, usize)], width: usize) -> String {
    let sep = separator(width);
    let row = columns
        .iter()
        .map(|(name, w)| {
            let padded = format!("{name:<w$}", w = *w);
            label(&padded)
        })
        .collect::<Vec<_>>()
        .join(" ");
    format!("{sep}\n{row}\n{sep}")
}

/// Pluralize: "1 task" / "3 tasks".
pub fn plural(count: usize, singular: &str) -> String {
    if count == 1 {
        format!("{count} {singular}")
    } else {
        format!("{count} {singular}s")
    }
}
