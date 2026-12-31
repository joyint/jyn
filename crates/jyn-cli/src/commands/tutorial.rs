// Copyright (c) 2026 Joydev GmbH (joydev.com)
// SPDX-License-Identifier: MIT

use anyhow::Result;
use clap::Args;

// The canonical Tutorial is docs/user/Tutorial.md;
// crates/jyn-cli/docs/user/Tutorial.md is a byte-identical copy because `cargo
// package` cannot reach files outside the crate. `just sync-tutorial` refreshes
// it; the unit test below catches drift.
const TUTORIAL: &str = include_str!("../../docs/user/Tutorial.md");

#[derive(Args)]
pub struct TutorialArgs {
    /// Browse the tutorial via a chapter / subchapter menu (TTY only).
    #[arg(short = 'i', long)]
    interactive: bool,
}

pub fn run(args: TutorialArgs) -> Result<()> {
    // Rendering and interactive browsing live in joy_core::tutorial, shared by
    // every Joyint CLI.
    joy_core::tutorial::run_markdown(TUTORIAL, args.interactive, true)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    /// Fails when the two Tutorial copies differ; run `just sync-tutorial` from
    /// the repo root.
    #[test]
    fn in_crate_tutorial_matches_canonical() {
        let canonical = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/user/Tutorial.md"
        ));
        let shipped = super::TUTORIAL;
        assert_eq!(
            canonical, shipped,
            "crates/jyn-cli/docs/user/Tutorial.md is out of sync with \
             docs/user/Tutorial.md. Run `just sync-tutorial`."
        );
    }
}
