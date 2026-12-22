// Copyright (c) 2026 Joydev GmbH (joydev.com)
// SPDX-License-Identifier: MIT

//! `jyn update` -- swap the binary in place, downloading a newer release when
//! one is available. Mirrors the binary self-update half of `joy update`
//! (JYN-0004-E6).
//!
//! Binaries installed via the cargo-dist installer carry an axoupdater
//! receipt. A `just install` or otherwise manually placed build in the install
//! dir (e.g. `~/.local/bin`) has no receipt, so we point the updater at the
//! release source and the running binary's directory and swap in place anyway
//! (overwriting an older local build). Only winget- and cargo-managed binaries
//! are left to their own package manager, with a hint.

use anyhow::Result;
use axoupdater::{AxoUpdater, AxoupdateError, ReleaseSource, ReleaseSourceType, Version};
use clap::Args;

use crate::color;

/// Cargo-dist installer writes the receipt under the crate package name
/// (`jyn-cli`), not the binary name `jyn`.
const PKG_NAME: &str = "jyn-cli";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Args)]
pub struct UpdateArgs {
    /// Read-only check; exit 2 if an update is available.
    #[arg(long)]
    pub check: bool,
}

pub fn run(args: UpdateArgs) -> Result<()> {
    if package_manager_hint().is_none() {
        let exe = std::env::current_exe().unwrap_or_default();
        if let Some(sentence) =
            unpublished_installer(cfg!(windows), has_receipt(), &exe, install_command())
        {
            anyhow::bail!(sentence);
        }
    }
    if args.check {
        return run_check();
    }

    println!("{}", color::label("jyn update"));
    if let Some((manager, cmd)) = package_manager_hint() {
        // winget / cargo manage the binary: never touch it, just point the
        // user at the right upgrade command.
        println!(
            "  {} {:<8} {}",
            color::inactive("-"),
            "binary",
            color::inactive(&format!("managed by {manager} ({CURRENT_VERSION})"))
        );
        println!("             upgrade with: {cmd}");
    } else {
        let (mark, detail) = update_in_place();
        println!("  {mark} {:<8} {detail}", "binary");
    }
    Ok(())
}

/// True when the running binary carries a cargo-dist install receipt.
fn has_receipt() -> bool {
    let mut updater = AxoUpdater::new_for(PKG_NAME);
    updater.load_receipt().is_ok()
}

/// On Windows jyn is installed by winget or from the archive, and no
/// installer script is published for it. A jyn there that carries an
/// installer receipt has no release `jyn update` could install from:
/// this says so, with the install command and the file to delete.
fn unpublished_installer(
    windows: bool,
    receipt: bool,
    exe: &std::path::Path,
    command: &str,
) -> Option<String> {
    (windows && receipt).then(|| {
        format!(
            "this jyn was installed with an installer that is no longer published. \
             Install jyn with `{command}`, then delete {}",
            exe.display()
        )
    })
}

/// `Some((manager, cmd))` means the binary is managed elsewhere and jyn must
/// not touch it (no network) -- just show the upgrade command. `None` means jyn
/// updates it in place: either it carries a cargo-dist receipt, or it sits in
/// the install dir (~/.local/bin, e.g. a `just install` build).
fn package_manager_hint() -> Option<(&'static str, String)> {
    // The binary itself, not a link to it: Homebrew links
    // /usr/local/bin/jyn into its Cellar on Intel Macs, and
    // /usr/local/bin alone says nothing about who put it there.
    let path = std::env::current_exe()
        .map(|p| std::fs::canonicalize(&p).unwrap_or(p))
        .map(|p| p.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if let Some(manager) = manager_by_path(&path) {
        Some(manager)
    } else if let Some(manager) = system_package(&path, |file| file.exists()) {
        Some(manager)
    } else if has_receipt() || path.contains("/.local/bin/") {
        None
    } else {
        // A build tree or a manual copy elsewhere: advise the install
        // command, without touching the network.
        Some(("another installer", install_command().to_string()))
    }
}

/// The command that installs jyn, in the form a person types on this
/// system: winget on Windows, the installer each release ships on Linux
/// and macOS. The one place this command is written.
fn install_command() -> &'static str {
    if cfg!(windows) {
        "winget install -s winget joyint.jyn"
    } else {
        "curl -fsSL https://github.com/joyint/jyn/releases/latest/download/jyn-cli-installer.sh | sh"
    }
}

/// Where the latest release and its .deb and .rpm packages are.
const LATEST_RELEASE: &str = "https://github.com/joyint/jyn/releases/latest";

/// The system package a binary in /usr/bin belongs to, read from what the
/// package left on disk and nothing else: dpkg keeps a file list per
/// installed package, the .rpm puts its licence under the package's own
/// name, the AUR package under its own. `exists` is the file system.
fn system_package(
    path: &str,
    exists: impl Fn(&std::path::Path) -> bool,
) -> Option<(&'static str, String)> {
    if path != "/usr/bin/jyn" {
        return None;
    }
    let new_package = format!("the new package from {LATEST_RELEASE}");
    if exists(std::path::Path::new("/var/lib/dpkg/info/joyint-jyn.list")) {
        Some(("the .deb package joyint-jyn", new_package))
    } else if exists(std::path::Path::new(
        "/usr/share/licenses/joyint-jyn/LICENSE",
    )) {
        Some(("the .rpm package joyint-jyn", new_package))
    } else if exists(std::path::Path::new(
        "/usr/share/licenses/joyint-jyn-bin/LICENSE",
    )) {
        Some((
            "the AUR package joyint-jyn-bin",
            "yay -Syu joyint-jyn-bin".to_string(),
        ))
    } else {
        None
    }
}

/// The package manager a binary at `path` (lower case) belongs to, with
/// the command that upgrades it there.
fn manager_by_path(path: &str) -> Option<(&'static str, String)> {
    if path.contains("microsoft\\winget") || path.contains("microsoft/winget") {
        Some(("winget", "winget upgrade -s winget joyint.jyn".to_string()))
    } else if path.contains("/.cargo/") || path.contains("\\.cargo\\") {
        Some(("cargo", "cargo install jyn-cli".to_string()))
    } else if path.contains("/cellar/")
        || path.starts_with("/opt/homebrew/")
        || path.contains("/.linuxbrew/")
    {
        // The Cellar on an Intel Mac and in Linuxbrew, /opt/homebrew on
        // Apple silicon, ~/.linuxbrew or /home/linuxbrew/.linuxbrew on Linux.
        Some(("Homebrew", "brew upgrade joyint/tap/jyn".to_string()))
    } else {
        None
    }
}

/// An updater ready to run. Uses the cargo-dist install receipt when present;
/// otherwise points at the GitHub release source and the running binary's
/// directory, so a receipt-less build (e.g. `just install` into `~/.local/bin`)
/// still checks-and-swaps, overwriting an older local build.
fn configured_updater() -> AxoUpdater {
    let mut updater = AxoUpdater::new_for(PKG_NAME);
    if updater.load_receipt().is_err() {
        updater.set_release_source(ReleaseSource {
            release_type: ReleaseSourceType::GitHub,
            owner: "joyint".to_string(),
            // repo is joyint/jyn, but cargo-dist publishes artifacts under the
            // crate/app name jyn-cli (jyn-cli-installer.sh, jyn-cli-*.tar.xz).
            name: "jyn".to_string(),
            app_name: "jyn-cli".to_string(),
        });
        if let Ok(version) = CURRENT_VERSION.parse::<Version>() {
            let _ = updater.set_current_version(version);
        }
        if let Some(dir) = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|d| d.to_string_lossy().into_owned()))
        {
            updater.set_install_dir(dir);
        }
    }
    updater
}

/// Download-and-swap when a newer release exists; a no-op when up to date.
fn update_in_place() -> (String, String) {
    let mut updater = configured_updater();
    match updater.run_sync() {
        Ok(Some(result)) => {
            let old = result
                .old_version
                .as_ref()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "unknown".to_string());
            let new = result.new_version.to_string();
            (
                color::success("ok"),
                color::success(&format!("updated {old} -> {new}")),
            )
        }
        Ok(None) => (
            color::success("ok"),
            color::inactive(&format!("up to date ({CURRENT_VERSION})")),
        ),
        // No newer (or no) release to install is not a failure: we already
        // have the latest. Only genuine problems (network, download, install)
        // are reported as failures, and never with axoupdater's raw wording.
        Err(
            AxoupdateError::NoStableReleases { .. }
            | AxoupdateError::ReleaseNotFound { .. }
            | AxoupdateError::VersionNotFound { .. },
        ) => (
            color::success("ok"),
            color::inactive(&format!("up to date ({CURRENT_VERSION})")),
        ),
        Err(e) => (
            color::warning("!"),
            color::warning(&format!("update failed: {e}")),
        ),
    }
}

/// Read-only audit: report whether a binary update is available without
/// touching anything. Exits with code 2 when an update is pending so
/// scripts and CI can detect staleness.
fn run_check() -> Result<()> {
    println!("{}", color::label("jyn update check"));

    if let Some((manager, cmd)) = package_manager_hint() {
        println!(
            "  {} {:<8} {}",
            color::inactive("-"),
            "binary",
            color::inactive(&format!("managed by {manager} ({CURRENT_VERSION})"))
        );
        println!("             upgrade with: {cmd}");
        return Ok(());
    }

    let mut updater = configured_updater();
    if updater.is_update_needed_sync().unwrap_or(false) {
        println!(
            "  {} {:<8} {}",
            color::warning("!"),
            "binary",
            color::warning(&format!("update available (current {CURRENT_VERSION})"))
        );
        std::process::exit(2);
    }

    println!(
        "  {} {:<8} {}",
        color::success("ok"),
        "binary",
        color::inactive(&format!("up to date ({CURRENT_VERSION})"))
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Windows jyn from the installer script that is no longer
    /// published ends in the install command and the file to delete,
    /// never in a failed download; nowhere else does this apply.
    #[test]
    fn a_windows_install_from_the_unpublished_installer_is_told_to_use_winget() {
        let exe = std::path::Path::new(r"C:\Users\troi\.local\bin\jyn.exe");
        let command = "winget install -s winget joyint.jyn";
        let sentence = unpublished_installer(true, true, exe, command).expect("a sentence");
        assert!(sentence.contains("no longer published"), "{sentence}");
        assert!(sentence.contains(command), "{sentence}");
        assert!(
            sentence.contains(r"C:\Users\troi\.local\bin\jyn.exe"),
            "{sentence}"
        );
        assert!(unpublished_installer(true, false, exe, command).is_none());
        assert!(unpublished_installer(false, true, exe, command).is_none());
    }

    #[test]
    fn a_system_package_is_told_where_the_new_one_is() {
        let only = |present: &'static str| {
            move |file: &std::path::Path| file == std::path::Path::new(present)
        };
        assert_eq!(
            system_package("/usr/bin/jyn", only("/var/lib/dpkg/info/joyint-jyn.list")),
            Some((
                "the .deb package joyint-jyn",
                "the new package from https://github.com/joyint/jyn/releases/latest".to_string()
            ))
        );
        assert_eq!(
            system_package(
                "/usr/bin/jyn",
                only("/usr/share/licenses/joyint-jyn/LICENSE")
            )
            .map(|(manager, _)| manager),
            Some("the .rpm package joyint-jyn")
        );
        assert_eq!(
            system_package(
                "/usr/bin/jyn",
                only("/usr/share/licenses/joyint-jyn-bin/LICENSE")
            ),
            Some((
                "the AUR package joyint-jyn-bin",
                "yay -Syu joyint-jyn-bin".to_string()
            ))
        );
        // a /usr/bin/jyn no package of ours names, and a binary elsewhere
        assert_eq!(system_package("/usr/bin/jyn", |_| false), None);
        assert_eq!(system_package("/usr/local/bin/jyn", |_| true), None);
    }

    #[test]
    fn a_homebrew_install_is_told_to_upgrade_through_brew() {
        let brew = Some(("Homebrew", "brew upgrade joyint/tap/jyn".to_string()));
        for path in [
            "/usr/local/cellar/jyn/0.9.0/bin/jyn",
            "/opt/homebrew/cellar/jyn/0.9.0/bin/jyn",
            "/opt/homebrew/bin/jyn",
            "/home/linuxbrew/.linuxbrew/cellar/jyn/0.9.0/bin/jyn",
            "/home/someone/.linuxbrew/bin/jyn",
        ] {
            assert_eq!(manager_by_path(path), brew, "{path}");
        }
        // what is not Homebrew's stays nobody's
        assert_eq!(manager_by_path("/usr/local/bin/jyn"), None);
        assert_eq!(manager_by_path("/home/someone/.local/bin/jyn"), None);
        assert_eq!(
            manager_by_path("/home/someone/.cargo/bin/jyn").map(|(m, _)| m),
            Some("cargo")
        );
    }
}
