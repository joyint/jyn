#!/usr/bin/env bash
# Copyright (c) 2026 Joydev GmbH (joydev.com)
# SPDX-License-Identifier: MIT
#
# The installer of the release and `jyn update`, before anything is
# released: this checkout is the latest release of a GitHub on this machine
# (release_server.py), with the installer scripts cargo-dist generates.
#
#   1. A fresh install, the installer piped into sh as the website says.
#   2. jyn 0.9.0, the last jyn with the first updater, installed from the
#      real GitHub: its `jyn update` ends in this checkout's jyn. Those
#      installs are out there for good, so this case stays.
#   3. This checkout's jyn updates itself to the release after it.
#   4. A jyn outside the installer's directory is named its upgrade and
#      not touched, although the receipt is there.
#
# Each case has a HOME of its own. Needs the network, curl and python3.
set -euo pipefail
cd "$(dirname "$0")/../../.."

OLD=0.9.0

for tool in curl python3 cargo; do
    command -v "$tool" >/dev/null || { echo "$tool is required" >&2; exit 1; }
done

work=$(mktemp -d)
server=
trap '[ -z "$server" ] || kill "$server" 2>/dev/null; rm -rf "$work"' EXIT
fail() { echo "installer: $*" >&2; exit 1; }

id=$(cargo pkgid -p jyn-cli)
version="${id##*[#@]}"
case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) target=x86_64-unknown-linux-gnu ;;
    Linux-aarch64) target=aarch64-unknown-linux-gnu ;;
    Darwin-x86_64) target=x86_64-apple-darwin ;;
    Darwin-arm64) target=aarch64-apple-darwin ;;
    *) fail "no installer for $(uname -s) $(uname -m)" ;;
esac

# The dist the release uses writes the scripts; a machine without it gets
# it for this run only.
dist_version=$(sed -n 's/^cargo-dist-version = "\(.*\)"/\1/p' dist-workspace.toml)
dist=$(command -v dist || true)
if [ -z "$dist" ] || [ "$("$dist" --version)" != "cargo-dist $dist_version" ]; then
    curl -fsSL "https://github.com/axodotdev/cargo-dist/releases/download/v$dist_version/cargo-dist-installer.sh" |
        env HOME="$work/dist" CARGO_HOME="$work/dist" CARGO_DIST_NO_MODIFY_PATH=1 sh >/dev/null 2>&1 ||
        fail "dist $dist_version could not be installed"
    dist="$work/dist/bin/dist"
fi
"$dist" build --artifacts=global >/dev/null 2>"$work/dist.log" || fail "dist: $(tail -5 "$work/dist.log")"

# The assets: both scripts under the names the updaters look for, and the
# archive of this system, laid out as the release lays it out.
release="$work/release"
mkdir -p "$release" "$work/jyn-cli-$target"
for script in jyn-cli-installer.sh jyn-cli-installer.ps1; do
    [ -f "target/distrib/$script" ] || fail "the release would carry no $script"
    cp "target/distrib/$script" "$release/"
done
cargo build --release -p jyn-cli
cp target/release/jyn LICENSE README.md "$work/jyn-cli-$target/"
tar -C "$work" -cJf "$release/jyn-cli-$target.tar.xz" "jyn-cli-$target"

echo "$version" >"$work/version"
python3 tests/end-to-end/install/release_server.py "$release" "$work/port" "$work/version" &
server=$!
for _ in $(seq 50); do [ -s "$work/port" ] && break; sleep 0.1; done
[ -s "$work/port" ] || fail "the local release server did not start"
url="http://127.0.0.1:$(cat "$work/port")"

# A person with a home of their own, on a system where GitHub is the local one.
as() {
    local home="$1"
    shift
    (cd "$home" && env -u XDG_CONFIG_HOME -u XDG_STATE_HOME -u CARGO_HOME HOME="$home" \
        JYN_CLI_INSTALLER_GHE_BASE_URL="$url" "$@")
}
is_new() {
    local bin="$1/.local/bin"
    [ "$("$bin/jyn" --version)" = "jyn $version" ] || fail "$2: $("$bin/jyn" --version)"
    cmp -s "$bin/jyn" target/release/jyn || fail "$2: jyn is not the released one"
}

# 1. a fresh install
new="$work/new"
mkdir -p "$new"
curl -fsSL "$url/jyn-cli-installer.sh" | as "$new" sh >"$work/log" 2>&1 || fail "the installer: $(tail -5 "$work/log")"
is_new "$new" "a fresh install"
as "$new" "$new/.local/bin/jyn" update --check >"$work/log" 2>&1 || fail "update --check: $(cat "$work/log")"
grep -q "up to date ($version)" "$work/log" || fail "a current jyn: $(cat "$work/log")"

# 2. the jyn that is out there
old="$work/old"
mkdir -p "$old"
curl -fsSL "https://github.com/joyint/jyn/releases/download/v$OLD/jyn-cli-installer.sh" |
    (cd "$old" && env -u XDG_CONFIG_HOME -u CARGO_HOME HOME="$old" sh) >"$work/log" 2>&1 ||
    fail "the installer of $OLD: $(tail -5 "$work/log")"
[ "$("$old/.local/bin/jyn" --version)" = "jyn $OLD" ] || fail "jyn $OLD did not install"
as "$old" "$old/.local/bin/jyn" update >"$work/log" 2>&1 || fail "jyn update of $OLD: $(cat "$work/log")"
is_new "$old" "jyn update of $OLD"

# 3. this jyn, once the next release is out. The archive is the same one,
# so a new inode shows that it was really installed again.
echo 999.0.0 >"$work/version"
status=0
as "$old" "$old/.local/bin/jyn" update --check >"$work/log" 2>&1 || status=$?
[ "$status" = 2 ] && grep -q "update available" "$work/log" || fail "update --check ($status): $(cat "$work/log")"
before=$(ls -i "$old/.local/bin/jyn")
as "$old" "$old/.local/bin/jyn" update >"$work/log" 2>&1 || fail "jyn update of $version: $(cat "$work/log")"
grep -q "updated $version -> 999.0.0" "$work/log" || fail "jyn update of $version: $(cat "$work/log")"
[ "$(ls -i "$old/.local/bin/jyn")" != "$before" ] || fail "jyn update of $version replaced nothing"
is_new "$old" "jyn update of $version"

# 4. a jyn the installer did not put where it is
mkdir "$old/elsewhere"
cp target/release/jyn "$old/elsewhere/"
as "$old" "$old/elsewhere/jyn" update >"$work/log" 2>&1 || fail "a jyn elsewhere: $(cat "$work/log")"
grep -q "no package manager" "$work/log" || fail "a jyn elsewhere: $(cat "$work/log")"
cmp -s "$old/elsewhere/jyn" target/release/jyn || fail "a jyn elsewhere was replaced"

echo "installer: a fresh install, jyn $OLD -> $version and jyn $version -> the next release all end in the released jyn"
