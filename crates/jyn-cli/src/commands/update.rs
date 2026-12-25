// Copyright (c) 2026 Joydev GmbH (joydev.com)
// SPDX-License-Identifier: MIT

//! `jyn update` -- name the command that upgrades jyn where it was
//! installed. jyn never replaces its own binary.

use anyhow::Result;
use clap::Args;

use crate::color;

const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Args)]
pub struct UpdateArgs {}

pub fn run(_args: UpdateArgs) -> Result<()> {
    let (installed_by, upgrade) = binary_channel();
    println!("{}", color::label("jyn update"));
    println!(
        "  {} {:<8} {}",
        color::inactive("-"),
        "binary",
        color::inactive(&format!("jyn {CURRENT_VERSION}, {installed_by}"))
    );
    println!("             upgrade with: {upgrade}");
    Ok(())
}

/// Where jyn came from and the command that upgrades it there, read from
/// the binary's own path, what a package left on disk and the receipt of
/// the shell installer. Anything else (a build tree, an archive unpacked
/// by hand) gets the release page and the package managers.
fn binary_channel() -> (&'static str, String) {
    // The binary itself, not a link to it: Homebrew links
    // /usr/local/bin/jyn into its Cellar on Intel Macs, and
    // /usr/local/bin alone says nothing about who put it there.
    let exe = std::env::current_exe()
        .map(|p| std::fs::canonicalize(&p).unwrap_or(p))
        .ok();
    let path = exe
        .as_deref()
        .map(|p| p.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    manager_by_path(&path)
        .or_else(|| system_package(&path, |file| file.exists()))
        .or_else(|| {
            let exe = exe.as_deref()?;
            let receipt = std::fs::read_to_string(installer_receipt_path()?).ok()?;
            shell_installer(exe, &receipt)
        })
        .unwrap_or(("no package manager", elsewhere()))
}

/// The upgrade of a jyn the shell installer put in place: the installer
/// again, in the form the website gives it.
const INSTALLER_UPGRADE: &str = "curl -fsSL get.joyint.com/jyn | sh";

/// Where the shell installer of the release (jyn-cli-installer.sh, made
/// by cargo-dist) leaves its receipt: in `$XDG_CONFIG_HOME/jyn-cli`, or
/// `~/.config/jyn-cli` without it, as the installer reads the variable.
fn installer_receipt_path() -> Option<std::path::PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|dir| !dir.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::Path::new(&home).join(".config"))
        })?;
    Some(config.join("jyn-cli").join("jyn-cli-receipt.json"))
}

/// The shell installer's channel when its `receipt` names the directory
/// the binary `exe` (canonical) runs from. A receipt alone is not enough:
/// jyn can have been installed there once and run from elsewhere now.
fn shell_installer(exe: &std::path::Path, receipt: &str) -> Option<(&'static str, String)> {
    let receipt: serde_json::Value = serde_json::from_str(receipt).ok()?;
    let prefix = std::path::PathBuf::from(receipt.get("install_prefix")?.as_str()?);
    let prefix = std::fs::canonicalize(&prefix).unwrap_or(prefix);
    (exe.parent() == Some(prefix.as_path()))
        .then(|| ("the shell installer", INSTALLER_UPGRADE.to_string()))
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

    #[test]
    fn a_shell_installer_install_is_told_to_run_the_installer_again() {
        let receipt = r#"{"binaries":["jyn"],"install_prefix":"/home/someone/.local/bin","provider":{"source":"cargo-dist","version":"0.31.0"},"source":{"app_name":"jyn-cli","name":"jyn","owner":"joyint","release_type":"github"},"version":"0.9.2"}"#;
        assert_eq!(
            shell_installer(
                std::path::Path::new("/home/someone/.local/bin/jyn"),
                receipt
            ),
            Some((
                "the shell installer",
                "curl -fsSL get.joyint.com/jyn | sh".to_string()
            ))
        );
        // a jyn run from elsewhere than the receipt names, and receipts
        // that name no directory
        assert_eq!(
            shell_installer(std::path::Path::new("/usr/local/bin/jyn"), receipt),
            None
        );
        assert_eq!(
            shell_installer(std::path::Path::new("/home/someone/.local/bin/jyn"), "{}"),
            None
        );
        assert_eq!(
            shell_installer(
                std::path::Path::new("/home/someone/.local/bin/jyn"),
                "not json"
            ),
            None
        );
    }
}
