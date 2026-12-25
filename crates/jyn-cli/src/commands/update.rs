// Copyright (c) 2026 Joydev GmbH (joydev.com)
// SPDX-License-Identifier: MIT

//! `jyn update` -- update jyn itself.
//!
//! Two ways and no third: a jyn the release's installer put in place
//! updates itself through `axoupdater`, which runs the installer of the
//! latest release; every other jyn belongs to what installed it, is never
//! touched, and gets that upgrade command named.

use anyhow::Result;
use axoupdater::{AxoUpdater, AxoupdateResult};
use clap::Args;

use crate::color;

/// The name the release's installer writes its receipt under and its
/// assets carry: the Cargo package, not the binary.
const PKG_NAME: &str = "jyn-cli";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Args)]
pub struct UpdateArgs {
    /// Read-only check; exit 2 if an update is available.
    #[arg(long)]
    pub check: bool,
}

pub fn run(args: UpdateArgs) -> Result<()> {
    let title = if args.check {
        "jyn update check"
    } else {
        "jyn update"
    };
    println!("{}", color::label(title));
    let binary = if args.check {
        check_binary()
    } else {
        update_binary()
    };
    print_binary_row(&binary);
    if binary == Binary::Available {
        std::process::exit(2);
    }
    Ok(())
}

/// What became of jyn itself.
#[derive(Debug, PartialEq)]
enum Binary {
    /// Not the installer's: never touched, its upgrade command is named.
    Foreign,
    Current,
    /// A newer release is there (`--check`).
    Available,
    /// Replaced by this version.
    Updated(String),
    /// The update or the check did not work out, and why.
    Failed(String),
}

fn print_binary_row(binary: &Binary) {
    let row = |mark: String, words: String| println!("  {mark} {:<8} {words}", "binary");
    match binary {
        Binary::Current => row(
            color::success("ok"),
            color::inactive(&format!("up to date ({CURRENT_VERSION})")),
        ),
        Binary::Available => row(
            color::warning("!"),
            color::warning(&format!("update available (current {CURRENT_VERSION})")),
        ),
        Binary::Updated(new) => row(
            color::success("ok"),
            color::success(&format!("updated {CURRENT_VERSION} -> {new}")),
        ),
        Binary::Failed(why) => {
            row(
                color::warning("!"),
                color::warning(&format!("update failed: {why}")),
            );
            println!("             install it anew with: {}", install_command());
        }
        Binary::Foreign => {
            let (installed_by, upgrade) = binary_channel();
            row(
                color::inactive("-"),
                color::inactive(&format!("jyn {CURRENT_VERSION}, {installed_by}")),
            );
            println!("             upgrade with: {upgrade}");
        }
    }
}

/// The updater of this jyn, when the release's installer put it in place:
/// its receipt is there and names the directory this very binary runs
/// from. `None` for every other jyn; a package manager's binary is that
/// manager's before any receipt counts.
fn updater() -> Option<AxoUpdater> {
    if package_manager().is_some() {
        return None;
    }
    let mut updater = AxoUpdater::new_for(PKG_NAME);
    updater.load_receipt().ok()?;
    updater
        .check_receipt_is_for_this_executable()
        .unwrap_or(false)
        .then_some(updater)
}

/// Whether a newer release is there, for a jyn that updates itself.
fn check_binary() -> Binary {
    match updater() {
        Some(mut updater) => checked(updater.is_update_needed_sync()),
        None => Binary::Foreign,
    }
}

fn checked(needed: AxoupdateResult<bool>) -> Binary {
    match needed {
        Ok(true) => Binary::Available,
        Ok(false) => Binary::Current,
        Err(e) => Binary::Failed(e.to_string()),
    }
}

/// Update a jyn that updates itself.
fn update_binary() -> Binary {
    let Some(mut updater) = updater() else {
        return Binary::Foreign;
    };
    match updater.run_sync() {
        Ok(Some(done)) => Binary::Updated(done.new_version.to_string()),
        Ok(None) => Binary::Current,
        Err(e) => Binary::Failed(e.to_string()),
    }
}

/// The package manager this binary belongs to, read from the binary's own
/// path and what a package left on disk.
fn package_manager() -> Option<(&'static str, String)> {
    // The binary itself, not a link to it: Homebrew links
    // /usr/local/bin/jyn into its Cellar on Intel Macs, and
    // /usr/local/bin alone says nothing about who put it there.
    let path = std::env::current_exe()
        .map(|p| std::fs::canonicalize(&p).unwrap_or(p))
        .map(|p| p.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    manager_by_path(&path).or_else(|| system_package(&path, |file| file.exists()))
}

/// Where a jyn that does not update itself came from and the command that
/// upgrades it there. Anything no package manager put there (a build tree,
/// an archive unpacked by hand) gets the release page and the managers.
fn binary_channel() -> (&'static str, String) {
    package_manager().unwrap_or(("no package manager", elsewhere()))
}

/// The command that installs jyn anew where the installer had put it, in
/// the form the website gives it. The PowerShell installer is offered
/// nowhere, so on Windows this is winget.
fn install_command() -> &'static str {
    if cfg!(windows) {
        "winget install -s winget joyint.jyn"
    } else {
        "curl -fsSL get.joyint.com/jyn | sh"
    }
}

/// The upgrade of a jyn no package manager knows.
fn elsewhere() -> String {
    format!(
        "the archive from {LATEST_RELEASE}, or install through winget, Homebrew, \
         the .deb or .rpm, or the AUR"
    )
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
    } else if path.contains("\\jyn-cli\\bin\\") {
        // The directory the release's .msi installs into, below
        // Program Files unless the person picked another place.
        Some((
            "the .msi installer",
            format!("the new .msi from {LATEST_RELEASE}"),
        ))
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A jyn no package manager knows is sent to the release page and
    /// the package managers, never to an installer script.
    #[test]
    fn a_jyn_from_nowhere_known_is_sent_to_the_release_page() {
        let upgrade = elsewhere();
        assert!(upgrade.contains(LATEST_RELEASE), "{upgrade}");
        for manager in ["winget", "Homebrew", ".deb", ".rpm", "AUR"] {
            assert!(upgrade.contains(manager), "{upgrade}");
        }
        assert!(!upgrade.contains("curl"), "{upgrade}");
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

    #[test]
    fn an_msi_install_is_told_where_the_new_msi_is() {
        assert_eq!(
            manager_by_path(r"\\?\c:\program files\jyn-cli\bin\jyn.exe"),
            Some((
                "the .msi installer",
                "the new .msi from https://github.com/joyint/jyn/releases/latest".to_string()
            ))
        );
        assert_eq!(manager_by_path(r"c:\tools\jyn.exe"), None);
    }

    /// A check that failed is a failure and never "up to date".
    #[test]
    fn a_check_that_failed_is_not_up_to_date() {
        assert_eq!(checked(Ok(false)), Binary::Current);
        assert_eq!(checked(Ok(true)), Binary::Available);
        let failed = checked(Err(axoupdater::AxoupdateError::NoInstallerForPackage {}));
        assert!(matches!(failed, Binary::Failed(_)), "{failed:?}");
    }
}
