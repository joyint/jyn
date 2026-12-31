// Copyright (c) 2026 Joydev GmbH (joydev.com)
// SPDX-License-Identifier: MIT

// Thin alias crate so `cargo install jyn` installs the `jyn` binary directly.
// All logic lives in jyn-cli.

fn main() -> anyhow::Result<()> {
    jyn_cli::run()
}
