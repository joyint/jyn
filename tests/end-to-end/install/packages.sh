#!/usr/bin/env bash
# The .deb and .rpm as the release builds them (packaging/linux/package.sh,
# the same nfpm.yaml and layout as the linux-packages job): their names,
# what they install, what they say about themselves, and a jyn that
# runs from the unpacked .deb. Without root: the .deb is unpacked into a
# throwaway directory and never installed.
set -euo pipefail
cd "$(dirname "$0")/../../.."

for tool in nfpm dpkg-deb rpm; do
    if ! command -v "$tool" >/dev/null; then
        echo "$tool is missing, the package check cannot run (see just doctor)" >&2
        exit 1
    fi
done

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail() { echo "packages: $*" >&2; exit 1; }

packaging/linux/package.sh "$work/out"

id=$(cargo pkgid -p jyn-cli)
version="${id##*[#@]}"
case "$(uname -m)" in x86_64) deb_arch=amd64 rpm_arch=x86_64 ;; aarch64) deb_arch=arm64 rpm_arch=aarch64 ;; esac
deb="$work/out/joyint-jyn_${version}-1_${deb_arch}.deb"
rpm="$work/out/joyint-jyn-${version}-1.${rpm_arch}.rpm"
[ -f "$deb" ] || fail "no $(basename "$deb"): $(ls "$work/out")"
[ -f "$rpm" ] || fail "no $(basename "$rpm"): $(ls "$work/out")"

files="/usr/bin/jyn
/usr/share/doc/joyint-jyn/README.md
/usr/share/licenses/joyint-jyn/LICENSE"
in_deb=$(dpkg-deb -c "$deb" | awk '$1 !~ /^d/ { sub(/^\./, "", $6); print $6 }' | sort)
[ "$in_deb" = "$files" ] || fail "the .deb holds
$in_deb"
q() { rpm --dbpath "$work/rpmdb" -qp "$@" "$rpm"; }
in_rpm=$(q -l | sort)
[ "$in_rpm" = "$files" ] || fail "the .rpm holds
$in_rpm"

field() { dpkg-deb -f "$deb" "$1"; }
[ "$(field Package)" = joyint-jyn ] || fail "deb Package: $(field Package)"
[ "$(field Version)" = "${version}-1" ] || fail "deb Version: $(field Version)"
[ "$(field Architecture)" = "$deb_arch" ] || fail "deb Architecture: $(field Architecture)"
[ "$(field Conflicts)" = jyn ] || fail "deb Conflicts: $(field Conflicts)"
[ "$(field Depends)" = "libc6 (>= 2.34), libgcc-s1" ] || fail "deb Depends: $(field Depends)"
[ "$(q --queryformat '%{NAME} %{VERSION} %{RELEASE} %{ARCH}')" = "joyint-jyn $version 1 $rpm_arch" ] ||
    fail "rpm: $(q --queryformat '%{NAME} %{VERSION} %{RELEASE} %{ARCH}')"
[ "$(q --conflicts)" = jyn ] || fail "rpm conflicts: $(q --conflicts)"
[ "$(q --requires | grep -v '^rpmlib(')" = "glibc >= 2.34
libgcc" ] || fail "rpm requires: $(q --requires)"
if dpkg-deb -I "$deb" | grep -F '${'; then fail "an unexpanded variable in the .deb"; fi
if q -i | grep -F '${'; then fail "an unexpanded variable in the .rpm"; fi

root="$work/root"
dpkg-deb -x "$deb" "$root"
[ "$("$root/usr/bin/jyn" --version)" = "jyn $version" ] || fail "jyn --version: $("$root/usr/bin/jyn" --version)"

echo "packages: $(basename "$deb") and $(basename "$rpm") hold what they should, jyn $version runs from the unpacked .deb"
