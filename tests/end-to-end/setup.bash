#!/usr/bin/env bash
# Common setup of the bats end-to-end tests (`just test-end-to-end`).
# Sources: https://bats-core.readthedocs.io/

# The product under test: the release build of this workspace, the
# binary a person has. `just test-end-to-end` builds it first. A missing
# build fails the case; no other jyn stands in for it.
JYN_BIN="${JYN_BIN:-${CARGO_TARGET_DIR:-$BATS_TEST_DIRNAME/../../target}/release/jyn}"
if [ ! -x "$JYN_BIN" ]; then
    echo "$JYN_BIN is not built; \`just test-end-to-end\` builds the release binary" >&2
    exit 1
fi
export PATH="$(dirname "$JYN_BIN"):$PATH"

setup() {
    TEST_DIR="$(mktemp -d)"
    cd "$TEST_DIR" || exit 1
}

teardown() {
    cd /
    rm -rf "$TEST_DIR"
}
export TZ=UTC
