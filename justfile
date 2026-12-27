# Jot -- Task Runner

# List recipes
default:
    @just --list

# The three kinds of tests are described in CONTRIBUTING.md (Testing).
# Every run goes through cargo-nextest, which gives each case a process
# of its own.

# The unit tests: the #[cfg(test)] modules in src/ (a filter narrows the run)
[positional-arguments]
test-units *ARGS:
    #!/usr/bin/env bash
    # Held back by a run of the same checkout (_once, --lock-only): the filter travels in JOYINT_TEST_ARGS.
    set -euo pipefail
    export JOYINT_TEST_ARGS
    JOYINT_TEST_ARGS=$(printf '%s\037' "$@")
    exec "{{just_executable()}}" _once _test-units "./" "" "" --lock-only

[private]
_test-units:
    #!/usr/bin/env bash
    set -euo pipefail
    IFS=$'\037' read -ra args <<< "${JOYINT_TEST_ARGS:-}"
    cargo nextest run --workspace --lib --bins ${args[@]+"${args[@]}"}

# The component tests: none in this repository
test-components *ARGS:
    @echo "no component tests in this repository"

# The unit and component tests, with the coverage statistics over both
test: (_once "_test" "./" "" "" "--lock-only")

[private]
_test:
    cargo llvm-cov clean --workspace
    cargo llvm-cov nextest --no-report --workspace --lib --bins
    cargo llvm-cov report

# The end-to-end tests against the release build: all groups, or one
# group (bats, install) with what narrows it (a bats --filter), unless
# exactly these inputs passed this selection before (--force)
[positional-arguments]
test-end-to-end *ARGS:
    #!/usr/bin/env bash
    # The same memory as `just check` (_once, JI-01AC-24), per selection:
    # the record is keyed by the exact arguments, a passed `bats` says
    # nothing about `all`.
    set -euo pipefail
    cd "{{justfile_directory()}}"
    force=() sel=()
    for arg in "$@"; do
        if [ "$arg" = --force ]; then force=(--force); else sel+=("$arg"); fi
    done
    [ ${#sel[@]} -gt 0 ] || sel=(all)
    export JOYINT_END_TO_END_ARGS
    JOYINT_END_TO_END_ARGS=$(printf '%s\037' "${sel[@]}")
    tag=$(printf '%s' "$JOYINT_END_TO_END_ARGS" | sha256sum | cut -c1-16)
    exec "{{just_executable()}}" _once _test-end-to-end "./ joy crypt" \
        "rustc -V; cargo -V; bats --version; nfpm --version; uname -s; echo arguments $tag" \
        "" ${force[@]+"${force[@]}"}

# The steps of `just test-end-to-end`, with the selection in JOYINT_END_TO_END_ARGS
[private]
_test-end-to-end:
    #!/usr/bin/env bash
    set -euo pipefail
    cd "{{justfile_directory()}}"
    IFS=$'\037' read -ra args <<< "${JOYINT_END_TO_END_ARGS:-all}"
    group="${args[0]}"
    set -- "${args[@]:1}"
    case "$group" in all|bats|install|release) ;;
        *) echo "unknown group: $group (all, bats, install, release)" >&2; exit 1 ;;
    esac
    if [ "$group" = all ] || [ "$group" = release ]; then
        # `just release` against a local origin, joy and cargo stood in
        bats tests/end-to-end/release/release.bats
    fi
    if [ "$group" = all ] || [ "$group" = bats ]; then
        cargo build --release -p jyn-cli
        bats ${1:+--filter "$1"} tests/end-to-end/*.bats
    fi
    if [ "$group" = all ] || [ "$group" = install ]; then
        # winget on Windows, the installer and `jyn update` elsewhere, and
        # on Linux the .deb and .rpm the release builds
        if [ "${OS:-}" = Windows_NT ]; then
            tests/end-to-end/install/winget.sh
        else
            tests/end-to-end/install/installer.sh
            [ "$(uname -s)" != Linux ] || tests/end-to-end/install/packages.sh
        fi
    fi

# Build the .deb and .rpm from the release build into target/packages,
# as the release job builds them from the release archive
packages:
    packaging/linux/package.sh target/packages

# Format all code
fmt:
    cargo fmt --all

# Check formatting
fmt-check:
    cargo fmt --all -- --check

# Lint all code
lint:
    cargo clippy --workspace -- -D warnings

# Abort if the local Rust stable toolchain is behind the latest release.
[private]
_toolchain-check:
    #!/usr/bin/env bash
    if rustup check stable 2>/dev/null | grep -q "Update available"; then
        echo "Error: Rust stable toolchain is outdated. Run 'rustup update stable'."
        exit 1
    fi

# Refresh the in-crate copy of the tutorial from the canonical doc.
# crates/jyn-cli ships its own copy because `cargo package` builds the
# crate in isolation; a unit test fails if the two drift.
sync-tutorial:
    mkdir -p crates/jyn-cli/docs/user
    cp docs/user/Tutorial.md crates/jyn-cli/docs/user/Tutorial.md

# The gate before every push: the static checks and `just test`.
# Run them, unless exactly these inputs passed before (--force)
check *ARGS: _toolchain-check (_once "_check" "./ joy crypt" "rustc -V; cargo -V; cargo nextest --version; cargo llvm-cov --version" "" ARGS)

# The steps of `just check`
[private]
_check: sync-tutorial fmt-check lint test

# Run a recipe as an invented person, never as the one signed in here
[private]
_clean-env recipe:
    #!/usr/bin/env bash
    # No test sees the data of the person at this machine: not their home,
    # accounts, tokens, keys or settings. This recipe is byte for byte the
    # same in every Joyint justfile, keep the copies identical. The environment starts empty and gets a home of its
    # own; what comes along is named below: the tools a build needs, and
    # what the run itself was given (JOYINT_*). The invented person is
    # signed in to the forges with tokens that are none, so a test that
    # reaches a real forge is refused there and goes red. --no-dotenv: an
    # .env holds release credentials.
    set -euo pipefail
    if [ -n "${JOYINT_CLEAN_ENV:-}" ]; then exec "{{just_executable()}}" --no-dotenv "{{recipe}}"; fi
    home=$(mktemp -d)
    trap 'rm -rf "$home"' EXIT
    mkdir -p "$home/.config/gh" "$home/.config/glab-cli" "$home/.config/tea"
    printf '[user]\n\tname = Test Person\n\temail = person@example.test\n[init]\n\tdefaultBranch = main\n' > "$home/.gitconfig"
    printf 'github.com:\n    user: nobody\n    oauth_token: gho_not-a-token\n    git_protocol: https\n' > "$home/.config/gh/hosts.yml"
    printf 'hosts:\n    gitlab.com:\n        user: nobody\n        token: glpat-not-a-token\n' > "$home/.config/glab-cli/config.yml"
    printf 'logins:\n- name: codeberg\n  url: https://codeberg.org\n  user: nobody\n  token: not-a-token\n' > "$home/.config/tea/config.yml"
    cargo="${CARGO_HOME:-$HOME/.cargo}" rustup="${RUSTUP_HOME:-$HOME/.rustup}"
    # The PATH in its own order, without what lies in the person's home,
    # except where a tool of the build lies. The shell of this recipe comes
    # first: Windows has a bash of its own (WSL).
    tools=:
    for tool in cargo cargo-nextest cargo-llvm-cov just node yarn bats python3 nfpm dist winget; do
        tool=$(command -v "$tool") && tools+="$(dirname "$tool"):"
    done
    path="$(dirname "$BASH")"
    IFS=: read -ra dirs <<< "$PATH"
    for dir in "${dirs[@]}"; do
        case "$dir" in "$HOME"|"$HOME"/*) [[ "$tools" == *":$dir:"* ]] || continue ;; esac
        path+=":$dir"
    done
    env=(HOME="$home" PATH="$path" CARGO_HOME="$cargo" RUSTUP_HOME="$rustup" JOYINT_CLEAN_ENV=1
        COREPACK_ENABLE_DOWNLOAD_PROMPT=0
        PLAYWRIGHT_BROWSERS_PATH="${PLAYWRIGHT_BROWSERS_PATH:-$HOME/.cache/ms-playwright}")
    if [ "${OS:-}" = Windows_NT ]; then
        own=$(cygpath -w "$home")
        mkdir -p "$home/AppData/Local" "$home/AppData/Roaming"
        env+=(USERPROFILE="$own" LOCALAPPDATA="$own\AppData\Local" APPDATA="$own\AppData\Roaming")
    fi
    while IFS= read -r -d '' var; do
        case "${var%%=*}" in
            TERM|COLORTERM|NO_COLOR|LANG|LC_*|TZ|TMPDIR|TMP|TEMP|CI|JOYINT_*|JOY_BIN|PLAYWRIGHT_MODULE|DISPLAY|WAYLAND_DISPLAY|XAUTHORITY) env+=("$var") ;;
            CARGO_TERM_COLOR|CARGO_INCREMENTAL|CARGO_TARGET_DIR|CARGO_BUILD_*|RUSTFLAGS|RUSTC_WRAPPER|SCCACHE_*|RUNNER_TEMP|RUNNER_TOOL_CACHE|GITHUB_ACTIONS) env+=("$var") ;;
            OS|SYSTEMROOT|SystemRoot|SYSTEMDRIVE|SystemDrive|WINDIR|windir|COMSPEC|ComSpec|PATHEXT|PROCESSOR_*|NUMBER_OF_PROCESSORS|Program*|PROGRAM*|CommonProgram*|COMMONPROGRAM*|MSYS*|MINGW*) env+=("$var") ;;
        esac
    done < <(env -0)
    env -i "${env[@]}" "{{just_executable()}}" --no-dotenv "{{recipe}}"

# Run a recipe unless exactly its inputs passed it before (--force)
[private]
_once recipe inputs tools vars *ARGS:
    #!/usr/bin/env bash
    # A green run is remembered (JI-01AC-24); this recipe is byte for byte
    # the same in every Joyint justfile, keep the copies identical. Inputs:
    # `./` or `./<path>` of this repository and `<repo>` or `<repo>:<path>`
    # of a sibling it builds against, each as committed, `.joy/` left out
    # (items and logs change no code); the output of each `tools` command;
    # whether each variable in `vars` is set; the recipe. Any of them with
    # uncommitted changes: run in full, remember nothing. Markers under
    # ${XDG_CACHE_HOME:-~/.cache}/joyint-check/<repo>/<recipe>/<key>, in CI
    # under the runner's tool cache. One run per checkout at a time: `just
    # test` starts with `cargo llvm-cov clean`, which removes the test
    # binaries of a run in progress (nextest exit 104). A second run waits
    # for the first (flock on a file next to the markers, held until this
    # script ends, passed on to the recipes it starts); `--lock-only` takes
    # the lock and remembers nothing.
    set -euo pipefail
    recipe="{{recipe}}" name="{{trim_start_match(recipe, "_")}}" force=false lockonly=false
    for arg in {{ARGS}}; do
        case "$arg" in
            --force) force=true ;;
            --lock-only) lockonly=true ;;
            *) echo "Unknown flag: $arg (use --force)" >&2; exit 1 ;;
        esac
    done
    top=$(git rev-parse --show-toplevel)
    repo=$(basename "$(git remote get-url origin 2>/dev/null || echo "$top")" .git)
    part() {
        local label="$1" dir="$2" path="$3"
        if [ ! -e "$dir/.git" ]; then echo "$label absent"; return 0; fi
        if [ -n "$(git -C "$dir" status --porcelain -- "$path" ':(exclude).joy')" ]; then
            echo "$repo: $label has uncommitted changes" >&2; return 1
        fi
        if [ "$path" = . ]; then
            echo "$label $(git -C "$dir" ls-tree HEAD | awk -F '\t' '$2 != ".joy"' | sha256sum)"
        else
            echo "$label $path $(git -C "$dir" rev-parse "HEAD:$path" 2>/dev/null || echo none)"
        fi
    }
    inputs() {
        local entry sib dir path tool tools var
        echo "recipe $name"
        for entry in {{inputs}}; do
            case "$entry" in
                ./*) path="${entry#./}"; part "$repo" "$top" "${path:-.}" || return 1 ;;
                *)   sib="${entry%%:*}"; dir="$top/$sib"
                     [ -e "$dir/.git" ] || dir="$(dirname "$top")/$sib"
                     path=.; [ "$entry" = "$sib" ] || path="${entry#*:}"
                     part "$sib" "$dir" "$path" || return 1 ;;
            esac
        done
        IFS=';' read -ra tools <<< "{{tools}}"
        for tool in "${tools[@]}"; do echo "$tool: $(eval "$tool" 2>&1 | head -1)"; done
        for var in {{vars}}; do echo "$var ${!var:+set}"; done
    }
    key() { local text; text=$(inputs) || return 1; printf '%s\n' "$text" | sha256sum | cut -c1-24; }
    cache="${RUNNER_TOOL_CACHE:+$RUNNER_TOOL_CACHE/joyint-check}"
    root="${JOYINT_CHECK_ROOT:-${cache:-${XDG_CACHE_HOME:-$HOME/.cache}/joyint-check}}"
    export JOYINT_CHECK_ROOT="$root"
    dir="$root/$repo/$name"
    lockfile="$root/$repo/lock-$(printf '%s' "$top" | sha256sum | cut -c1-16)"
    if [ "${JOYINT_CHECK_LOCK:-}" != "$lockfile" ]; then
        if command -v flock >/dev/null; then
            mkdir -p "$root/$repo"
            exec 9>"$lockfile"
            flock -n 9 || { echo "$repo: another run in this checkout is in progress, waiting for it to finish"; flock 9; }
            export JOYINT_CHECK_LOCK="$lockfile"
        else
            echo "$repo: flock is missing, a second run in this checkout is not held back" >&2
        fi
    fi
    if $lockonly; then exec "{{just_executable()}}" _clean-env "$recipe"; fi
    if before=$(key); then
        if ! $force && [ -f "$dir/$before" ]; then
            echo "$repo: inputs $before passed \`just $name\` before ($(cat "$dir/$before")). Nothing in them changed, so this run passes on that verdict; \`just $name --force\` runs it again."
            exit 0
        fi
    else
        before=""
        echo "$repo: \`just $name\` runs in full and is not remembered"
    fi
    "{{just_executable()}}" _clean-env "$recipe"
    if [ -n "$before" ] && after=$(key 2>/dev/null) && [ "$after" = "$before" ]; then
        mkdir -p "$dir"
        echo "green $(date -u +%Y-%m-%dT%H:%M:%SZ)${GITHUB_RUN_ID:+ in $GITHUB_SERVER_URL/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID}" > "$dir/$before.$$"
        mv "$dir/$before.$$" "$dir/$before"
    fi

# Check tools and deps
doctor:
    #!/usr/bin/env bash
    red=$'\033[31m' reset=$'\033[0m'
    ok()   { local v; v=$("$1" --version 2>/dev/null | head -n1) && [ -n "$v" ] && echo "  $2: $v" || echo "  $2: ok"; }
    miss() { printf "  %s%s: MISSING%s\n" "$red" "$1" "$reset"; }
    opt()  { printf "  %s%s: MISSING (optional, %s)%s\n" "$red" "$1" "$2" "$reset"; }
    command -v cargo         >/dev/null && ok cargo cargo           || miss cargo
    command -v rustfmt       >/dev/null && ok rustfmt rustfmt       || miss rustfmt
    command -v clippy-driver >/dev/null && ok clippy-driver clippy  || miss clippy
    cargo --list 2>/dev/null | grep -q nextest && echo "  cargo-nextest: ok" || miss "cargo-nextest (cargo install cargo-nextest --locked)"
    cargo --list 2>/dev/null | grep -q 'llvm-cov' && echo "  cargo-llvm-cov: ok" || miss "cargo-llvm-cov (cargo install cargo-llvm-cov --locked)"
    command -v bats          >/dev/null && ok bats bats             || opt "bats" "pacman -S bats, for just test-end-to-end"
    command -v nfpm          >/dev/null && echo "  nfpm: $(nfpm --version 2>/dev/null | awk '/^GitVersion:/ {print $2}')" || opt "nfpm" "https://nfpm.goreleaser.com/docs/install/, for just packages and just test-end-to-end install"
    command -v dpkg-deb      >/dev/null && ok dpkg-deb dpkg-deb     || opt "dpkg-deb" "apt install dpkg, for just test-end-to-end install"
    command -v rpm           >/dev/null && ok rpm rpm               || opt "rpm" "apt install rpm, for just test-end-to-end install"
    command -v gh            >/dev/null && ok gh "gh (GitHub CLI)" || opt "gh" "https://cli.github.com"

# Install cargo tools for development
setup:
    cargo install cargo-nextest --locked
    rustup component add llvm-tools-preview
    cargo install cargo-llvm-cov --locked

# Install to ~/.local/bin/
install:
    cargo build --release -p jyn-cli && mkdir -p ~/.local/bin && cp target/release/jyn ~/.local/bin/jyn

# Auto-commit known generated files (.joy/, lockfiles)
[private]
auto-commit:
    #!/usr/bin/env bash
    files=(.joy/ Cargo.lock package-lock.json yarn.lock)
    staged=false
    for f in "${files[@]}"; do
        # no pipe into `grep -q`: under pipefail git dies of SIGPIPE when
        # many files changed, and the files stay uncommitted without a word
        if [ -n "$(git status --porcelain -- "$f" 2>/dev/null)" ]; then
            git add "$f"
            staged=true
        fi
    done
    if [ "$staged" = true ]; then
        git commit --quiet -m "chore: update generated files [no-item]"
        echo "Committed pending changes."
    fi

# Release the branch integration: versions, tag, push, publish (bump: patch, minor, or major; prerelease: e.g. alpha, beta, rc1; --dry-run; --force: no question; --empty: also without closed items, for a new version of a dependency)
release *ARGS:
    #!/usr/bin/env bash
    set -euo pipefail
    stop() { echo "Not releasing: $1"; exit 1; }
    bump=patch prerelease="" dry="" force="" empty=""
    for arg in {{ARGS}}; do
        case "$arg" in
            --dry-run) dry=--dry-run ;;
            --force) force=--force ;;
            --empty) empty=1 ;;
            patch|minor|major) bump=$arg ;;
            -*) stop "unknown flag $arg (--dry-run, --force, --empty)." ;;
            *) prerelease=$arg ;;
        esac
    done
    # --force needs a joy whose release record takes it (JOY-0303-47).
    [ -z "$force" ] || grep -q -- --force <<< "$(joy release record --help 2>/dev/null)" \
        || stop "the installed joy does not know 'joy release record --force' yet; update joy, or release without --force."
    # The release is cut from the validated state: the branch integration,
    # as origin has it. It writes the versions, records and tags them,
    # pushes and publishes, and tests nothing: that state passed every
    # test before it was handed on for validation.
    branch=$(git symbolic-ref -q --short HEAD || echo "a detached HEAD")
    [ "$branch" = integration ] \
        || stop "the checkout is on $branch, not on the branch integration (git switch integration)."
    git fetch -q origin || stop "origin cannot be reached."
    git rev-parse -q --verify refs/remotes/origin/integration >/dev/null \
        || stop "origin has no branch integration: no state has been handed on for validation."
    git merge-base --is-ancestor origin/integration HEAD \
        || stop "the local integration is behind or apart from origin/integration (git merge --ff-only origin/integration)."
    # A dry run takes every step and leaves out only what cannot be taken
    # back (push, the tag on the forge, the uploads, the forge release);
    # what it commits and tags here is taken back when it ends.
    if [ -n "$dry" ]; then
        [ -z "$(git status --porcelain)" ] || stop "a dry run starts from a clean checkout, so it can leave it as it found it."
        start=$(git rev-parse HEAD)
        tags_before=$(git tag -l)
        trap 'git reset -q --hard "$start"; LC_ALL=C comm -13 <(LC_ALL=C sort <<< "$tags_before") <(git tag -l | LC_ALL=C sort) | xargs -r git tag -d >/dev/null; echo "Dry run: the checkout is back at ${start:0:8}."' EXIT
    fi
    # Run again after a failure: a tagged HEAD is released already and is
    # only published (push, crates, forge release are idempotent).
    if tag=$(git describe --tags --exact-match HEAD 2>/dev/null); then
        echo "$tag is recorded already; publishing it."
        just publish $dry
        exit 0
    fi
    just auto-commit
    if ! command -v joy >/dev/null 2>&1 || ! [ -f ".joy/project.yaml" ]; then
        echo "No Joy project found. Use joy init to set up."
        exit 1
    fi
    if [ -z "$empty" ] && ! joy release show >/dev/null 2>&1; then
        echo "No items closed since last release."
        exit 0
    fi
    # Joy logs every invocation to .joy/logs/YYYY-MM-DD.log, so the
    # `joy release show` above may have dirtied the tree. Absorb those
    # writes before the clean check, otherwise the release aborts on
    # its own audit trail.
    just auto-commit
    if [ -n "$(git status --porcelain)" ]; then
        echo "Error: working tree is not clean:"
        git status --short | sed -n '1,20s/^/  /p'
        exit 1
    fi
    echo "Bumping version files..."
    unreleased=$(git rev-parse HEAD)
    joy release bump "$bump" "$prerelease"
    echo "Refreshing Cargo.lock..."
    cargo update --workspace
    # The record commits only what joy wrote, the version files. The lock
    # file refreshed for the bumped version goes in before it: left
    # uncommitted behind the tag, it keeps this checkout changed, and the
    # umbrella release that follows stops on that.
    if ! git diff --quiet Cargo.lock; then
        git add Cargo.lock
        git commit --quiet -m "chore: Cargo.lock for the release [no-item]"
    fi
    joy release record "$bump" "$prerelease" $force
    # Answered no, joy records nothing and still ends well. Without the tag
    # nothing is published, and the checkout goes back to before the bump.
    if ! tag=$(git describe --tags --exact-match HEAD 2>/dev/null); then
        git reset -q --hard "$unreleased"
        stop "the release was not recorded, so nothing was published."
    fi
    echo "Tagged ${tag}; publishing it."
    just publish $dry

# Upload crates to crates.io only. Idempotent: already-uploaded
# versions are skipped. The local-first path calls this via
# `just publish`; publish.yml is manual-only for recovery runs.
# The forge release is handled separately by `joy release publish`.
publish-crates *ARGS: sync-tutorial
    #!/usr/bin/env bash
    set -euo pipefail
    # A dry run packages and verifies every crate of the workspace
    # together and uploads nothing: one at a time, a crate whose new
    # dependency is not on crates.io yet could not be verified.
    #
    # Within `just release-all --dry-run`, a sibling repository released
    # earlier in the same run (joy and crypt before jyn) uploaded nothing, so
    # crates.io lacks what this tree takes from it. release-all names those
    # siblings' checkouts in DRY_RUN_RELEASED, and only their crates stand
    # in for crates.io here. A sibling that is not released in that run is
    # not named, so a dependency on unreleased work still fails as it would
    # in the real run. The checkout is back at its old version by now; the
    # requirements on sibling crates are "0", which it meets.
    if [ "{{ARGS}}" = --dry-run ]; then
        patches=()
        if [ -n "${DRY_RUN_RELEASED:-}" ]; then
            taken=$(cargo metadata --format-version 1 | jq -c '[.packages[] | select(.source == null) | .name]')
            for dir in $DRY_RUN_RELEASED; do
                while read -r name path; do
                    patches+=(--config "patch.crates-io.$name.path=\"$path\"")
                done < <(cargo metadata --format-version 1 --no-deps --manifest-path "$dir/Cargo.toml" \
                    | jq -r --argjson taken "$taken" '.packages[] | select(.publish == null and (.name | IN($taken[]))) | "\(.name) \(.manifest_path | rtrimstr("/Cargo.toml"))"')
            done
        fi
        cargo publish --workspace --dry-run ${patches[@]+"${patches[@]}"}
        exit 0
    fi
    if [ -z "${CARGO_REGISTRY_TOKEN:-}" ]; then
        echo "Error: CARGO_REGISTRY_TOKEN is not set."
        echo "  - Local: add it to the umbrella's .env (see .env.example)."
        echo "  - CI: export it from the runner's secret store."
        exit 1
    fi
    # Order matters: dependents after dependencies.
    # Order matters: dependents after dependencies. jyn (alias crate)
    # must publish last because it depends on jyn-cli being on crates.io.
    crates=(jyn-core jyn-cli jyn)
    for crate in "${crates[@]}"; do
        version=$(cargo pkgid --quiet -p "$crate" 2>/dev/null | sed 's/.*[#@]\(.*\)/\1/')
        if [ -z "$version" ]; then
            echo "Warning: could not resolve version for $crate, skipping."
            continue
        fi
        # cargo search lags the registry by minutes, so we also catch
        # "already uploaded" from the actual publish call below.
        if cargo search "$crate" --limit 1 2>/dev/null | grep -qE "^$crate = \"$version\""; then
            echo "$crate $version already on crates.io, skipping."
            continue
        fi
        echo "Publishing $crate $version..."
        if ! out=$(cargo publish -p "$crate" 2>&1); then
            # Two cargo error variants both mean "version already published":
            # - "is already uploaded": registry rejected the upload
            # - "already exists on crates.io index": cargo's pre-check
            if echo "$out" | grep -qE "is already uploaded|already exists on crates.io index"; then
                echo "$crate $version already on crates.io (registry confirmed), skipping."
            else
                echo "$out" >&2
                exit 1
            fi
        else
            echo "$out"
        fi
        sleep 5
    done
    echo "crates.io uploads complete."

# Full publish: upload crates + push + create forge release. Called
# per sub by `just release-all -P` in the umbrella. crates.io upload
# runs first so a failed upload leaves only a local tag to drop.
# Publish workspace crates, then push + forge release.
publish *ARGS:
    #!/usr/bin/env bash
    set -euo pipefail
    dry=""
    for arg in {{ARGS}}; do
        case "$arg" in
            --dry-run) dry=--dry-run ;;
            *) echo "unknown flag: $arg (--dry-run)" >&2; exit 1 ;;
        esac
    done
    just publish-crates $dry
    if [ -n "$dry" ]; then
        echo "Dry run: would push $(git symbolic-ref -q --short HEAD) and $(git describe --tags --exact-match HEAD 2>/dev/null || echo 'no tag') to origin and create the forge release."
        exit 0
    fi
    joy release publish

# Publish the .deb and .rpm of the released <version> (with or without the
# v) to packages.joyint.com/jyn, with the signed lists apt and dnf read. The
# release's publish-packages job runs it; packaging/linux/publish.sh names
# the environment it needs.
publish-packages version:
    "{{source_directory()}}/packaging/linux/publish.sh" "{{version}}"

# Push the AUR package joyint-jyn-bin for the published release <version>
# (with or without the v): the template in packaging/aur takes the
# release's checksums, is test-built and goes to the AUR with its
# .SRCINFO. Arch only; the release's AUR job (.github/workflows/aur.yml)
# runs it in an Arch container with the AUR key.
publish-aur version:
    #!/usr/bin/env bash
    set -euo pipefail
    for t in makepkg curl git; do command -v "$t" >/dev/null || { echo "$t not found: the AUR package is built on Arch"; exit 1; }; done
    version="{{version}}"
    version="${version#v}"
    pkg=joyint-jyn-bin
    out="{{source_directory()}}/target/aur/$pkg"
    rm -rf "$out"; mkdir -p "$out"
    base="https://github.com/joyint/jyn/releases/download/v$version"
    sha() {
        curl -fsSL --proto '=https' --retry 6 --retry-delay 20 --retry-all-errors \
            "$base/jyn-cli-$1-unknown-linux-gnu.tar.xz.sha256" | cut -d' ' -f1
    }
    x86_64=$(sha x86_64 || true)
    aarch64=$(sha aarch64 || true)
    if [ ${#x86_64} -ne 64 ] || [ ${#aarch64} -ne 64 ]; then
        echo "no published checksums for v$version: publish the release first"
        exit 1
    fi
    sed -e "s|@PKGVER@|${version//-/_}|g" -e "s|@VER@|$version|g" \
        -e "s|@SHA256_X86_64@|$x86_64|" -e "s|@SHA256_AARCH64@|$aarch64|" \
        "{{source_directory()}}/packaging/aur/$pkg/PKGBUILD" > "$out/PKGBUILD"
    cd "$out"
    makepkg --printsrcinfo > .SRCINFO
    # --nodeps: nothing is built, the release archive is repacked; the
    # libraries it runs on are needed where it is installed, not here.
    makepkg --force --cleanbuild --noconfirm --nodeps
    repo=$(mktemp -d)
    trap 'rm -rf "$repo"' EXIT
    git clone "ssh://aur@aur.archlinux.org/$pkg.git" "$repo"
    cp PKGBUILD .SRCINFO "$repo/"
    cd "$repo"
    git add PKGBUILD .SRCINFO
    git diff --cached --quiet && { echo "AUR already at $version"; exit 0; }
    git commit -m "Update to $version"
    git push origin HEAD:master
