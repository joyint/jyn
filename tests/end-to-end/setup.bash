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

# The local day N days from today, as YYYY-MM-DD: BSD date (macOS) counts
# with -v, GNU date (Linux, Git Bash) with -d.
day_from_today() {
    if date -v+0d >/dev/null 2>&1; then
        date -v"$(printf '%+d' "$1")d" +%Y-%m-%d
    else
        date -d "$1 days" +%Y-%m-%d
    fi
}

# In-place sed that BSD (macOS) and GNU both accept.
sed_inplace() {
    local expr="$1" f
    shift
    for f in "$@"; do
        sed -i.bak "$expr" "$f"
        rm -f "$f.bak"
    done
}

# Put a line before the first one that starts with a word: sed's \n in a
# replacement is GNU only. Args: <word> <line> <file>.
line_before() {
    awk -v word="$1" -v line="$2" '!done && index($0, word) == 1 { print line; done = 1 } { print }' "$3" > "$3.new"
    mv "$3.new" "$3"
}

# Whether this is Windows, where the tests run in Git Bash.
on_windows() { [ "${OS:-}" = Windows_NT ]; }
