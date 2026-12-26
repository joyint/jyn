#!/usr/bin/env bash
# Copyright (c) 2026 Joydev GmbH (joydev.com)
# SPDX-License-Identifier: MIT
#
# The end-to-end test of the Windows install: what a customer does, done
# here. winget installs jyn, jyn.exe answers, and winget removes it
# again, so the machine is left as it was.
#
#   tests/end-to-end/install/winget.sh
#
# winget carries the version of its last merged manifest, which trails a
# fresh release until the winget pull request is merged; so the check is
# that a released version installs and runs, not that it is the newest.
#
# It refuses to start where jyn is installed through winget already: the
# uninstall at the end would take the person's own jyn with it. Needs the
# network and winget; fails when either is missing.
set -euo pipefail

REPO="joyint/jyn"
ID="joyint.jyn"
FAILED=0
# What makes winget run without a question: the terms of the source and of
# the package taken in advance, and no prompt at all.
QUIET=(--exact --source winget --accept-source-agreements --disable-interactivity)

ok()   { printf '  ok   %s\n' "$1"; }
fail() { printf '  FAIL %s : %s\n' "$1" "$2"; FAILED=1; }

command -v winget >/dev/null || { echo "winget is required" >&2; exit 1; }

# The published releases, without drafts and prereleases. Every release
# object carries tag_name, draft and prerelease once, in that order; the
# assets inside it carry none of them. In CI the job token lifts the API's
# rate limit.
tags="$(curl -fsSL ${GITHUB_TOKEN:+-H "Authorization: Bearer $GITHUB_TOKEN"} \
        "https://api.github.com/repos/$REPO/releases?per_page=50" |
    grep -oE '"(tag_name|draft|prerelease)": *("[^"]*"|true|false)' |
    awk -F': *' '
        /tag_name/   { gsub(/"/, "", $2); tag = $2 }
        /draft/      { draft = $2 }
        /prerelease/ { if (draft == "false" && $2 == "false") print tag }')"
[ -n "$tags" ] || { echo "the releases API named no release" >&2; exit 1; }

if winget list --id "$ID" "${QUIET[@]}" >/dev/null 2>&1; then
    echo "$ID is installed through winget on this machine already; this test would remove it" >&2
    exit 1
fi

printf '\n  winget: %s\n\n' "$ID"

if out="$(winget install --id "$ID" "${QUIET[@]}" --accept-package-agreements 2>&1)"; then
    # winget puts a portable package under its Packages directory and links
    # the commands it names into Links; the PATH it extends reaches new
    # shells only, so the files are looked up where winget put them.
    packages="$(cygpath -u "${LOCALAPPDATA:?}")/Microsoft/WinGet/Packages"
    jyn="$(find "$packages" -path "*${ID}_*" -name jyn.exe 2>/dev/null | head -1)"
    if [ -n "$jyn" ] && version="$("$jyn" --version 2>&1)" &&
       printf '%s\n' "$tags" | grep -qx "v${version##* }"; then
        ok "winget installs a released jyn and jyn.exe answers ($version)"
    else
        fail "winget installs a released jyn and jyn.exe answers" "jyn.exe: '${jyn:-none}', --version: '${version:-}'"
    fi
    if winget uninstall --id "$ID" "${QUIET[@]}" >/dev/null 2>&1 &&
       ! winget list --id "$ID" "${QUIET[@]}" >/dev/null 2>&1; then
        ok "winget removes jyn again"
    else
        fail "winget removes jyn again" "winget list still names $ID"
    fi
else
    fail "winget installs a released jyn" "$(printf '%s' "$out" | tail -3 | tr '\n' ' ')"
fi

printf '\n'
if [ "$FAILED" -ne 0 ]; then
    printf '  install checks failed\n\n'
    exit 1
fi
printf '  all install checks passed\n\n'
