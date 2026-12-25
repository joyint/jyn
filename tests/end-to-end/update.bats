#!/usr/bin/env bats
# A jyn the installer did not put in place is named its upgrade and never
# replaced: the release build under test sits in a build tree. The jyn that
# updates itself is tested in install/installer.sh.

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
