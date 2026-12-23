#!/usr/bin/env bats
# jyn update names the command that upgrades jyn where it was installed
# and never replaces the binary. The release build under test sits in a
# build tree, which no package manager owns.

load setup

@test "jyn update sends a jyn no package manager knows to the release page" {
    before=$(sha256sum "$JYN_BIN")
    run jyn update
    [ "$status" -eq 0 ]
    [[ "$output" == *"no package manager"* ]]
    [[ "$output" == *"upgrade with: the archive from https://github.com/joyint/jyn/releases/latest"* ]]
    [[ "$output" != *"curl"* ]]
    [ "$(sha256sum "$JYN_BIN")" = "$before" ]
}
