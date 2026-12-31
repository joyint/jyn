# Load the umbrella's `.env`, or one here, so that `just distribute` finds
# CARGO_REGISTRY_TOKEN.
set dotenv-load

# Where `just distribute` brings a release, in this order
channels := "crates.io winget homebrew aur packages"

# List recipes
default:
    @just --list

# The three kinds of tests are described in CONTRIBUTING.md (Testing). Every run
# goes through cargo-nextest, which gives each case a process of its own.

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
    # The same memory as `just check` (_once), per selection: the record is
    # keyed by the exact arguments, so a passed `bats` says nothing about `all`.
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
        bats tests/end-to-end/release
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

# crates/jyn-cli ships its own copy because `cargo package` builds the crate in
# isolation; a unit test fails if the two drift.
# Refresh the in-crate copy of the tutorial from the canonical doc.
sync-tutorial:
    mkdir -p crates/jyn-cli/docs/user
    cp docs/user/Tutorial.md crates/jyn-cli/docs/user/Tutorial.md

# The gate before every push: the static checks and `just test`.
# Run them, unless exactly these inputs passed before (--force)
check *ARGS: _toolchain-check (_once "_check" "./ joy crypt" "rustc -V; cargo -V; cargo nextest --version; cargo llvm-cov --version" "" ARGS)

[private]
_check: sync-tutorial fmt-check lint guard-comments test

# Byte for byte the same in every Joyint justfile, keep the copies identical.
# Guard comments against item ids, author names and dates, and shipped text against item ids
guard-comments:
    #!/usr/bin/env perl
    use strict; use warnings; use utf8;
    binmode STDOUT, ':utf8';
    my $id = qr/\b(?:JI|JAPP|JP|JOY|JISITE|CRYPT|JVSC|JYN|JON|JUDGE)-(?:(?:MS|JOB)-[0-9A-F]{2,4}|[0-9A-F]{4})(?:-[0-9A-F]{2})?\b/;
    my $month = 'Jan(?:uary)?|Feb(?:ruary)?|Mar(?:ch)?|Apr(?:il)?|May|June?|July?|Aug(?:ust)?|Sep(?:t(?:ember)?)?|Oct(?:ober)?|Nov(?:ember)?|Dec(?:ember)?';
    my $date = qr/\b(?:\d{4}-[01]\d-[0-3]\d(?!\d)|(?:$month)\.?,? (?:\d{1,2},? )?20\d\d\b)/;

    # First names, last names and logins of the authors, without tools and test accounts.
    my %names;
    for (`git log --format='%an <%ae>'`) {
        utf8::decode($_);
        next if !/\@[\w-]+\.\w/ || /<noreply\@|\@example\.|\b(?:bot|ci|server)\b/i;
        my ($author, $mail) = /^(.*) <(.*?)\@/ or next;
        $names{$mail} = 1 if $mail =~ s/^\d+\+//;
        $names{$author} = 1 if $author !~ /[@.]/;
        $names{ucfirst $_} = 1 for grep { /^\pL{3,}$/ } map { split /[\s.]|(?<=\p{Ll})(?=\p{Lu})/ } $author =~ s/\@.*//r, $mail;
    }
    my $names = join('|', map { quotemeta } sort { length $b <=> length $a } keys %names) || '(?!)';
    my $name = qr/(?<![\w@.\/-])(?:$names)(?![\w@\/-]|\.\w)/;
    my $any_case = qr/(?<![\w@.\/-])(?:$names)(?![\w@\/-]|\.\w)/i;

    # Per language: what is stepped over, and what is a comment.
    my $string = qr/"(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*'/s;
    my $block = qr{/\*.*?\*/}s;
    my $line = qr{(?<![:\w])//[^\n]*};
    my $template; $template = qr/`(?:[^`\\\$]++|\\.|\$(?!\{)|\$(\{(?:[^{}`"'\/]++|$string|$block|$line|(??{$template})|(?-1)|["'\/])*\}))*`/s;
    my $regex = qr{(?<=[(,=:\[!&|?;])\s*+/(?![/*])(?:[^/\\\n\[]|\\.|\[(?:[^\]\\\n]|\\.)*\])+/};
    my $heredoc = qr/<<[-~]?\s*(['"]?)(\w+)\g{-2}[^\n]*\n.*?\n\s*\g{-1}(?=\n)/s;
    my @rust = (qr/\bb?c?r(#*)".*?"\g{-1}|"(?:[^"\\]|\\.)*"|'(?:[^'\\\n]|\\(?:u\{\w+\}|x..|.))'/s, qr{//[^\n]*|(/\*(?:[^*/]++|\*(?!/)|/(?!\*)|(?-1))*\*/)}s);
    my @script = (qr/$string|$template|$regex/, qr/$line|$block/);
    my @hash = (qr/$heredoc|""".*?"""|'''.*?'''|$string/s, qr/(?:^|(?<=\s))#(?!!)[^\n]*/m);
    my %language = (rs => \@rust, css => [$string, $block], (map { $_ => \@script } qw(ts tsx js mjs cjs proto)),
        map { $_ => \@hash } qw(sh bash bats justfile yml yaml toml py ps1 env));
    my $title = qr/\b(?:describe|it|test)\b(?:\.\w+|\([^()]*\))*\s*\(?\s*(?:$string|`[^`]*`)/;
    my $no_comments = qr{(?:^|/)(?:fixtures|bindings|vendor)/|\.gen\.|^crates/[^/]+/(?:data|templates|docs)/|^website/content/|/joy-merge\.yml$};
    my $not_shipped = qr{(?:^|/)(?:tests?|testing|fixtures|end[-_]to[-_]end|\.github)/|\.test\.|/tests\.rs$|^(?:infra|migrations)/|(?:^|/)justfile$|\.lock$|^(?!README)[A-Z]+\.md$|/schema/[A-Z]+\.md$|^docs/(?!user/|ai/)};

    my (@hits, %ordinary, %seen);
    my $hit = sub { my ($at, $kind, $what, $advice) = @_; push @hits, [@_] unless $seen{"$at $what"}++ };
    for my $file (split /\0/, `git ls-files -zco --exclude-standard -- . ':!.joy'`) {
        next if -l $file || !-f $file;
        open my $in, '<:raw', $file or die "guard-comments: $file: $!\n";
        my $text = do { local $/; <$in> } // '';
        utf8::decode($text) or next;
        if ($text =~ $id && $file !~ $not_shipped) {
            my $shipped = $text =~ s{^#\[cfg\(test\)\]\n(?:mod \w+ \{.*\z|.*?^\}$)}{$& =~ tr/\n//cdr}gemsr;
            my $number = 0;
            for (split /\n/, $shipped) {
                $number++;
                $hit->("$file:$number", 'item id', $1, 'say it in words; an example id belongs to an invented project') while /($id)/g;
            }
        }
        my ($ending) = map { $_ // () } $file =~ m{(?:^|/)\.(env)[^/]*$|(\w+)$};
        my $lang = $language{$ending // ''} or next;
        next if $file =~ $no_comments || $text !~ /$id|$date|$any_case/;
        my ($skip, $comment) = @$lang;
        while ($text =~ /(?<title>$title)|$skip|(?<comment>$comment)/g) {
            my $is_title = defined $+{title};
            my $found = $+{title} // $+{comment} // next;
            my $number = 1 + (substr($text, 0, $-[0]) =~ tr/\n//);
            for (split /\n/, $found) {
                my $at = "$file:" . $number++;
                $hit->($at, 'item id', $1, 'say what the code does, git blame leads to the item') while /($id)/g;
                next if $is_title;
                my $bare = s/`[^`]*`|"[^"]*"//gr;
                $hit->($at, 'date', $1, 'take it out, or quote it if it is an example value') while $bare =~ /($date)/g;
                next if /copyright|SPDX|licen[sc]e/i;
                $hit->($at, 'name', $1, 'take it out, git blame leads to the author') while /($name)/g;
                while (/($any_case)/g) { $ordinary{ucfirst $1} = 1 if $1 eq lc $1 }
            }
        }
    }
    @hits = grep { $_->[1] ne 'name' || !$ordinary{$_->[2]} } @hits;
    print "$_->[0]: $_->[1] $_->[2]: $_->[3]\n" for @hits;
    exit 1 if @hits;
    my @words = grep { delete $names{$_} } sort keys %ordinary;
    print "guard-comments: no item ids, no dates, none of ", scalar(keys %names), " names of authors\n";
    print "guard-comments: ordinary words here, not checked as names: @words\n" if @words;
    print "guard-comments: shallow checkout, checked only the names in its own commits\n" if `git rev-parse --is-shallow-repository` =~ /true/;

# Run a recipe as an invented person, never as the one signed in here
[private]
_clean-env recipe:
    #!/usr/bin/env bash
    # No test sees the data of the person at this machine: not their home,
    # accounts, tokens, keys or settings. The environment starts empty with a
    # home of its own; what comes along is named below. The invented person has
    # invalid forge tokens, so a test that reaches a real forge fails.
    # --no-dotenv: an .env holds release credentials. Byte for byte the same in
    # every Joyint justfile, keep the copies identical.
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
    # The PATH in its own order, without what lies in the person's home, except
    # where a tool of the build lies. The shell of this recipe comes first:
    # Windows has a bash of its own (WSL).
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
    # Skips a run that passed on the same inputs. Byte for byte the same in
    # every Joyint justfile, keep the copies identical.
    #
    # Inputs: `./` or `./<path>` of this repository and `<repo>` or
    # `<repo>:<path>` of a sibling it builds against, each as committed, without
    # `.joy/`; the output of each `tools` command; whether each variable in
    # `vars` is set; the recipe. With uncommitted changes in any of them it runs
    # in full and remembers nothing. Markers:
    # ${XDG_CACHE_HOME:-~/.cache}/joyint-check/<repo>/<recipe>/<key>, in CI
    # under the runner's tool cache.
    #
    # One run per checkout at a time: `cargo llvm-cov clean` removes the test
    # binaries of a run in progress (nextest exit 104). A second run waits
    # (flock on a file next to the markers, held until this script ends, passed
    # on to the recipes it starts); `--lock-only` takes the lock and remembers
    # nothing.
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

# Shows what will be released, asks once and does exactly that. --dry-run ends
# after the overview and changes nothing. --test-run takes every step here,
# publishes nothing and puts everything back. The release is cut from the
# validated state, the branch integration as origin has it, and runs no tests.
# This recipe is the same text in every Joyint justfile, keep the copies
# identical.
# Release the branch integration: versions, tag, push, forge release (bump: patch, minor, or major; prerelease: e.g. alpha, beta, rc1; --dry-run: only the overview; --test-run: all of it, nothing published; --force: no question)
release *ARGS:
    #!/usr/bin/env bash
    set -euo pipefail
    stop() { echo "Not releasing: $1"; exit 1; }
    bump=patch prerelease="" mode="" force=""
    for arg in {{ARGS}}; do
        case "$arg" in
            --dry-run|--test-run)
                [ -z "$mode" ] || [ "$mode" = "$arg" ] || stop "--dry-run only shows, --test-run runs: name one of them."
                mode=$arg ;;
            --force) force=1 ;;
            patch|minor|major) bump=$arg ;;
            -*) stop "unknown flag $arg (--dry-run, --test-run, --force)." ;;
            *) prerelease=$arg ;;
        esac
    done
    for tool in joy jq; do command -v "$tool" >/dev/null || stop "$tool is missing."; done
    [ -f .joy/project.yaml ] || stop "there is no Joy project here (joy init)."
    # The question is asked here, so joy has to record without its own.
    grep -q -- --force <<< "$(joy release record --help 2>/dev/null)" \
        || stop "the installed joy does not know 'joy release record --force' yet; update joy."
    # "$@": what does not count, the files `just auto-commit` takes along
    clean() {
        [ -n "$(git status --porcelain -- . "${@}")" ] || return 0
        echo "Error: working tree is not clean:"
        git status --short -- . "${@}" | sed -n '1,20s/^/  /p'
        # A submodule's line says only that it changed; say what in it.
        git submodule foreach --quiet 'if [ -n "$(git status --porcelain)" ]; then echo "  in $sm_path:"; git status --short | sed -n "1,10s/^/    /p"; fi'
        exit 1
    }

    # The overview. It is drawn in a throwaway copy (see _look).
    name=$(basename "$(git remote get-url origin)" .git)
    branch=$(git symbolic-ref -q --short HEAD || echo "a detached HEAD")
    [ "$branch" = integration ] \
        || stop "the checkout of $name is on $branch, not on the branch integration (git switch integration)."
    look=$(mktemp -d)
    trap 'rm -rf "$look"' EXIT
    just _look . "$look/$name" || stop "$name could not be looked at (see above)."
    git -C "$look/$name" merge-base --is-ancestor refs/remotes/origin/integration "$(git rev-parse HEAD)" \
        || stop "the local integration of $name is behind or apart from origin/integration (git merge --ff-only origin/integration)."
    if [ "$mode" = --test-run ]; then
        clean
    else
        clean ':(exclude).joy' ':(exclude)*Cargo.lock' ':(exclude)package-lock.json' ':(exclude)yarn.lock'
    fi
    if tag=$(git describe --tags --exact-match HEAD 2>/dev/null); then
        # Run again after a failure: what is recorded is only published.
        echo "$name: $tag is recorded already, it is only published."
    else
        shown=$(cd "$look/$name" && joy --json release show 2> "$look/error") \
            || { cat "$look/error"; stop "joy cannot read the releases of $name (see above)."; }
        last=$(jq -r '.data.previous_version // empty' <<< "$shown")
        last=${last:-$(git describe --tags --abbrev=0 --match 'v*' 2>/dev/null || echo v0.0.0)}
        if [ "$(jq '.data.closed_item_ids | length' <<< "$shown")" = 0 ]; then
            echo "$name: no items closed since $last, so there is nothing to release."
            exit 0
        fi
        next=$(just _next-version "$last" "$bump" "$prerelease")
        echo "$name: $last -> $next"
        (cd "$look/$name" && joy release show)
    fi
    if [ "$mode" = --dry-run ]; then
        echo "Dry run: this is what would be released; nothing was changed."
        exit 0
    fi
    if [ -z "$force" ]; then
        read -rp "Release $name ${tag:-$next}${mode:+ (test run, nothing is published)}? [y/N] " answer || true
        [[ "$answer" == [yY] ]] || { echo "Aborted."; exit 0; }
    fi

    # The release. Until it is recorded, a failure puts the checkout back; a
    # test run always does.
    git fetch -q origin || stop "origin cannot be reached."
    git merge-base --is-ancestor origin/integration HEAD \
        || stop "origin/integration of $name moved meanwhile; run this again."
    undo="" tags_before=$(git tag -l)
    finish() {
        rm -rf "$look"
        [ -n "$undo" ] || return 0
        git reset -q --hard "$undo"
        git clean -qfd -- .joy
        LC_ALL=C comm -13 <(LC_ALL=C sort <<< "$tags_before") <(git tag -l | LC_ALL=C sort) | xargs -r git tag -d >/dev/null
        echo "The checkout of $name is back at ${undo:0:8}."
    }
    trap finish EXIT
    [ -z "$mode" ] || undo=$(git rev-parse HEAD)
    if [ -n "$tag" ]; then
        just publish $mode
        exit 0
    fi
    just auto-commit
    clean
    undo=${undo:-$(git rev-parse HEAD)}
    joy release bump "$next"
    # The record commits only what joy wrote, the version files. A lock file
    # refreshed for the new versions goes in before it.
    while IFS= read -r lock; do
        echo "Refreshing $lock..."
        (cd "$(dirname "$lock")" && cargo update --workspace)
    done < <(git ls-files '*Cargo.lock')
    if ! git diff --quiet -- '*Cargo.lock'; then
        git add -- '*Cargo.lock'
        git commit --quiet -m "chore: Cargo.lock for the release [no-item]"
    fi
    if just --show _package-check >/dev/null 2>&1; then
        just _package-check || stop "the crates of $name cannot be packaged (see above)."
    fi
    joy release record "$next" --force
    [ "$(git tag --points-at HEAD -l "$next")" = "$next" ] || stop "joy did not record $next, so nothing was published."
    [ -n "$mode" ] || undo=""
    echo "Tagged $next; publishing it."
    just publish $mode

# An overview must change nothing here, but joy writes its log and may migrate a
# project on any call, and a fetch moves branches and tags: all of that happens
# to the copy. It stands on the checkout's integration or, where that is missing
# or older, on origin's, with joy's own files as in the checkout. The same text
# in every Joyint justfile, keep the copies identical.
# Copy the checkout <dir> into <to>, with origin's integration and tags
[private]
_look dir to:
    #!/usr/bin/env bash
    set -euo pipefail
    dir=$(cd "{{dir}}" && pwd)
    git clone -q --shared --no-checkout --origin checkout "$dir" "{{to}}"
    cd "{{to}}"
    git remote add origin "$(git -C "$dir" remote get-url origin)"
    git fetch -q --force --tags origin '+refs/heads/integration*:refs/remotes/origin/integration*' \
        || { echo "origin of $(basename "{{to}}") cannot be reached."; exit 1; }
    there=$(git rev-parse -q --verify refs/remotes/origin/integration) \
        || { echo "origin of $(basename "{{to}}") has no branch integration: no state has been handed on for validation."; exit 1; }
    here=$(git rev-parse -q --verify refs/remotes/checkout/integration || echo "$there")
    ! git merge-base --is-ancestor "$here" "$there" || here=$there
    git remote remove checkout
    git checkout -q --detach "$here"
    if [ -d "$dir/.joy" ] && [ "$(git -C "$dir" rev-parse HEAD)" = "$here" ]; then
        rm -rf .joy
        cp -R "$dir/.joy" .joy
    fi
    for key in user.name user.email; do
        ! value=$(git -C "$dir" config "$key") || git config "$key" "$value"
    done

# By the rule of `joy release bump`: a prerelease (0.26.0-rc1) is finished by
# the release it was for, and the same label again counts up (rc1.1). The
# release hands joy the result. The same text in every Joyint justfile, keep the
# copies identical.
# Print the version after <current> for a bump and a prerelease label
[private]
_next-version current bump prerelease="":
    #!/usr/bin/env bash
    set -euo pipefail
    label="{{prerelease}}"
    [[ "{{current}}" =~ ^v?([0-9]+)\.([0-9]+)\.([0-9]+)(-(.+))?$ ]] || { echo "not a version: {{current}}" >&2; exit 1; }
    major=${BASH_REMATCH[1]} minor=${BASH_REMATCH[2]} patch=${BASH_REMATCH[3]} was=${BASH_REMATCH[5]}
    case "{{bump}}" in
        patch) [ -n "$was" ] || patch=$((patch + 1)) ;;
        minor) [ -n "$was" ] && [ "$patch" = 0 ] || minor=$((minor + 1)); patch=0 ;;
        major) [ -n "$was" ] && [ "$minor.$patch" = 0.0 ] || major=$((major + 1)); minor=0 patch=0 ;;
    esac
    if [ -n "$label" ] && [ "$was" = "$label" ]; then
        label+=.1
    elif [ -n "$label" ] && [[ "$was" == "$label".* ]] && [[ "${was#"$label".}" =~ ^[0-9]+$ ]]; then
        label+=.$((${was#"$label".} + 1))
    fi
    echo "v$major.$minor.$patch${label:+-$label}"

# Run by `release` before it records. The crates are verified together: one at a
# time, a crate whose new dependency is not on crates.io yet fails. Crates taken
# by path from a sibling repository stand in for crates.io.
# Package and verify the crates of the workspace, without an upload
[private]
_package-check:
    #!/usr/bin/env bash
    set -euo pipefail
    siblings=()
    while read -r name path; do
        siblings+=(--config "patch.crates-io.$name.path=\"$path\"")
    done < <(cargo metadata --format-version 1 | jq -r '.workspace_root as $root | .packages[]
        | select(.source == null and .publish == null and (.manifest_path | startswith($root + "/") | not))
        | "\(.name) \(.manifest_path | rtrimstr("/Cargo.toml"))"')
    # --allow-dirty: the new versions are recorded only after this
    cargo publish --workspace --dry-run --allow-dirty ${siblings[@]+"${siblings[@]}"}

# Uploads the tag <version>, never the checkout. Versions already on crates.io
# are skipped, so it can be run again.
# Upload the crates of a released version to crates.io
[private]
publish-crates version:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -z "${CARGO_REGISTRY_TOKEN:-}" ]; then
        echo "Error: CARGO_REGISTRY_TOKEN is not set."
        echo "  - Local: add it to the umbrella's .env (see .env.example)."
        echo "  - CI: export it from the runner's secret store."
        exit 1
    fi
    # Under target/, not in the temporary directory, which may be memory.
    url=$(git remote get-url origin)
    out="{{justfile_directory()}}/target/crates"
    rm -rf "$out"
    mkdir -p "$out"
    git -c advice.detachedHead=false clone -q --depth 1 --branch "{{version}}" "$url" "$out/jyn"
    # Beside it the repositories it takes crates from by path, at the
    # releases its lock file names.
    for sibling in joy:joy-core crypt:joy-crypt; do
        locked=$(awk -v name="\"${sibling#*:}\"" '$1 == "name" && $3 == name { getline; gsub(/"/, "", $3); print $3 }' "$out/jyn/Cargo.lock")
        git -c advice.detachedHead=false clone -q --depth 1 --branch "v$locked" "${url%/*}/${sibling%:*}.git" "$out/${sibling%:*}"
    done
    export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-{{justfile_directory()}}/target}"
    cd "$out/jyn"
    # Order matters: dependents after dependencies. jyn (alias crate) must
    # publish last because it depends on jyn-cli being on crates.io.
    crates=(jyn-core jyn-cli jyn)
    for crate in "${crates[@]}"; do
        version=$(cargo pkgid --quiet -p "$crate" 2>/dev/null | sed 's/.*[#@]\(.*\)/\1/')
        if [ -z "$version" ]; then
            echo "Warning: could not resolve version for $crate, skipping."
            continue
        fi
        # cargo search lags the registry by minutes, so "already uploaded" is
        # also caught from the actual publish call below.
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

# Push the commits and the tag and create the forge release (--test-run: only say so)
publish *ARGS:
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{ARGS}}" in
        "") ;;
        --test-run)
            echo "Test run: would push $(git symbolic-ref -q --short HEAD) and $(git describe --tags --exact-match HEAD 2>/dev/null || echo 'no tag') to origin and create the forge release."
            exit 0 ;;
        *) echo "unknown flag: {{ARGS}} (--test-run)" >&2; exit 1 ;;
    esac
    joy release publish

# Shows which version goes to which channel and what is not possible yet,
# asks for each channel and starts only what is confirmed. --dry-run ends
# after the overview. The same text in every Joyint justfile that has it,
# keep the copies identical.
# Bring a released version to the external channels, each one confirmed (version: default the newest release; --dry-run: only the overview)
distribute *ARGS:
    #!/usr/bin/env bash
    set -euo pipefail
    stop() { echo "Not distributing: $1"; exit 1; }
    version="" dry=""
    for arg in {{ARGS}}; do
        case "$arg" in
            --dry-run) dry=1 ;;
            -*) stop "unknown flag $arg (--dry-run)." ;;
            *) version=$arg ;;
        esac
    done
    name=$(basename "$(git remote get-url origin)" .git)
    plan=$(just _channels "$version") || stop "$name could not be looked at (see above)."
    [ -n "$plan" ] || { echo "$name: nothing is released yet."; exit 0; }
    version=$(head -1 <<< "$plan" | cut -d'|' -f3)
    echo "$name $version:"
    while IFS='|' read -r _ label _ _ text _; do echo "  $label: $text"; done <<< "$plan"
    if [ -n "$dry" ]; then
        echo "Dry run: this is what could be started; nothing was."
        exit 0
    fi
    confirmed=()
    while IFS='|' read -r channel label _ state _; do
        [ "$state" = ready ] || continue
        read -rp "$name $version to $label? [y/N] " answer <&3 || true
        [[ "$answer" != [yY] ]] || confirmed+=("$channel")
    done 3<&0 <<< "$plan"
    [ ${#confirmed[@]} -gt 0 ] || { echo "Nothing was started."; exit 0; }
    failed=0
    for channel in "${confirmed[@]}"; do just _distribute-to "$channel" "$version" || failed=1; done
    exit "$failed"

# One line per channel: <channel>|<its name>|<version>|<state>|<what the
# overview says>|<crates it uploads>|<crates it misses on crates.io>. State is
# `ready`, `waits` (for those crates and nothing else) or `no`. Read only. The
# same text in every Joyint justfile that has it, keep the copies identical.
# Say for each channel, or the one named, what can be done with a version
[private]
_channels version="" only="":
    #!/usr/bin/env bash
    set -euo pipefail
    stop() { echo "Not distributing: $1" >&2; exit 1; }
    url=$(git remote get-url origin)
    refs=$(git -c versionsort.suffix=- ls-remote --tags --refs --sort=v:refname origin 'v*') || stop "origin cannot be reached."
    [ -n "$refs" ] || exit 0
    tags=$(sed 's#.*refs/tags/##' <<< "$refs")
    version="{{version}}"
    version=v$(sed 's/^v//' <<< "${version:-$(tail -1 <<< "$tags")}")
    grep -qxF -- "$version" <<< "$tags" || stop "origin has no release $version."
    # The tag itself, from here or, where it is not here, from origin.
    at=$(sed -n "s#[[:space:]]refs/tags/$version\$##p" <<< "$refs") from=.
    if ! git cat-file -e "$at^{commit}" 2>/dev/null; then
        from=$(mktemp -d)
        trap 'rm -rf "$from"' EXIT
        git init -q --bare "$from"
        git -C "$from" fetch -q --depth 1 "$url" "refs/tags/$version" || stop "the tag $version cannot be fetched."
    fi
    # A version cut before `distribute` existed went to every channel with its
    # release: it is not sent a second time.
    build="" sent="" with_release=""
    grep -q '^distribute ' <<< "$(git -C "$from" show "$at:justfile")" || with_release="went out with its release, before there was a just distribute"
    # Nothing goes out before the build the tag started is through.
    if [ -z "$with_release" ] && [ -f .github/workflows/release.yml ]; then
        repo=$(sed -E 's#^.*[:/]([^/:]+/[^/]+)$#\1#; s#\.git$##' <<< "$url")
        runs=$(gh run list -R "$repo" --workflow release.yml --branch "$version" --event push --limit 5 \
            --json databaseId,status,conclusion --jq '.[]|"\(.databaseId) \(.status) \(.conclusion)"') \
            || stop "gh cannot read the release builds of $repo."
        if [ -z "$runs" ]; then
            build="not possible yet, its build never ran"
        elif ! grep -q ' completed success$' <<< "$runs"; then
            if grep -qv ' completed ' <<< "$runs"; then
                build="not possible yet, its build is still running"
            else
                build="not possible yet, its build is red (again: gh run rerun ${runs%% *} -R $repo --failed)"
            fi
        fi
        sent=$(gh run list -R "$repo" --workflow distribute.yml --limit 100 \
            --json status,conclusion,displayTitle --jq '.[]|"\(.displayTitle)|\(.status)|\(.conclusion)"') \
            || stop "gh cannot read the distributions of $repo."
    fi
    on_crates_io() {
        local name=$1 path answer
        case ${#name} in
            1|2) path=${#name}/$name ;;
            3) path=3/${name:0:1}/$name ;;
            *) path=${name:0:2}/${name:2:2}/$name ;;
        esac
        answer=$(curl -sSL --proto '=https' --retry 3 -w '\n%{http_code}' "https://index.crates.io/$path") \
            || stop "crates.io cannot be reached."
        case "${answer##*$'\n'}" in
            200) grep -qF "\"vers\":\"$2\"" <<< "$answer" ;;
            404) return 1 ;;
            *) stop "crates.io does not answer for $name." ;;
        esac
    }
    # The newest version after this one that was sent to $1, or is on its
    # way: an older one would put the channel back.
    newest_sent() {
        awk -F'|' -v channel=": $1" '
            NR == FNR {
                at = length($1) - length(channel)
                if (at > 0 && substr($1, at + 1) == channel && ($2 != "completed" || $3 == "success")) sent[substr($1, 1, at)]
                next
            }
            $1 in sent { newest = $1 }
            END { print newest }' <(echo "$sent") <(awk -v version="$version" 'after; $0 == version { after = 1 }' <<< "$tags")
    }
    for channel in {{channels}}; do
        [ -z "{{only}}" ] || [ "$channel" = "{{only}}" ] || continue
        state=ready text=ready brings="" misses=""
        case "$channel" in
            homebrew) label=Homebrew ;;
            aur) label=AUR ;;
            packages) label="apt and dnf repositories" ;;
            app-store) label="App Store Connect" ;;
            marketplace) label="VS Code Marketplace" ;;
            open-vsx) label="Open VSX" ;;
            *) label=$channel ;;
        esac
        if [[ "$version" == *-* && "$channel" != crates.io && "$channel" != app-store ]]; then
            state=no text="not for a prerelease"
        elif [ -n "$with_release" ]; then
            state=no text=$with_release
        elif [ "$channel" = crates.io ]; then
            # The crates `publish-crates` uploads, and what the lock file of
            # the tag takes from another repository.
            for crate in $(just --show publish-crates | sed -n 's/^ *crates=(\(.*\))$/\1/p'); do
                brings+="${brings:+ }$crate=${version#v}"
                [ "$text" = missing ] || on_crates_io "$crate" "${version#v}" || text=missing
            done
            if [ "$text" = ready ]; then
                state=no text="there already"
            else
                text=ready
                own=$(git -C "$from" grep -hE '^name = ' "$at" -- '*Cargo.toml' | sed -E 's/^name = "(.*)".*/\1/')
                locked=$(git -C "$from" show "$at:Cargo.lock" | awk '
                    function crate() { if (name != "" && !source) print name, version; name = ""; source = 0 }
                    /^\[\[package\]\]/ { crate() }
                    /^name = / { gsub(/"/, "", $3); name = $3 }
                    /^version = / { gsub(/"/, "", $3); version = $3 }
                    /^source = / { source = 1 }
                    END { crate() }')
                while read -r crate locked_at; do
                    [ -n "$crate" ] && ! grep -qxF -- "$crate" <<< "$own" || continue
                    on_crates_io "$crate" "$locked_at" || misses+="${misses:+ }$crate=$locked_at"
                done <<< "$locked"
                if [ -n "$build" ]; then
                    state=no text=$build
                elif [ -z "${CARGO_REGISTRY_TOKEN:-}" ]; then
                    state=no text="not possible, CARGO_REGISTRY_TOKEN is not set (the umbrella's .env)"
                elif [ -n "$misses" ]; then
                    state=waits text="not possible yet, not on crates.io: $(sed 's/ /, /g; s/=/ /g' <<< "$misses")"
                fi
            fi
        elif [ -n "$build" ]; then
            state=no text=$build
        elif newer=$(newest_sent "$channel") && [ -n "$newer" ]; then
            state=no text="no, the newer $newer was sent there already"
        else
            case "$(grep -F -- "$version: $channel|" <<< "$sent" | head -1)" in
                "") ;;
                *"|completed|success") state=no text="sent already" ;;
                *"|completed|"*) text="ready, its last run failed" ;;
                *) state=no text="on its way already" ;;
            esac
        fi
        echo "$channel|$label|$version|$state|$text|$brings|$misses"
    done

# Asks again right before what is possible: time has passed since the overview.
# Crates are uploaded from here, everything else by a run of distribute.yml. The
# same text in every Joyint justfile that has it, keep the copies identical.
# Bring a released version to one channel, without a question
[private]
_distribute-to channel version:
    #!/usr/bin/env bash
    set -euo pipefail
    name=$(basename "$(git remote get-url origin)" .git)
    plan=$(just _channels "{{version}}" "{{channel}}") || exit 1
    IFS='|' read -r _ label version state text _ <<< "$plan"
    [ "$state" = ready ] || { echo "$name $version to $label, not started: $text"; exit 1; }
    if [ "{{channel}}" = crates.io ]; then
        just publish-crates "$version"
        exit 0
    fi
    repo=$(git remote get-url origin | sed -E 's#^.*[:/]([^/:]+/[^/]+)$#\1#; s#\.git$##')
    gh workflow run distribute.yml -R "$repo" --ref main -f tag="$version" -f channel="{{channel}}"
    echo "$name $version to $label: started, its run: gh run list -R $repo -w distribute.yml"

# Needs the environment named in packaging/linux/publish.sh; the packages job of
# distribute.yml runs it.
# Publish the .deb and .rpm of the released <version> (with or without the v) to packages.joyint.com/jyn, with the signed lists apt and dnf read.
publish-packages version:
    "{{source_directory()}}/packaging/linux/publish.sh" "{{version}}"

# Arch only; the aur job of .github/workflows/distribute.yml runs it in an Arch
# container with the AUR key.
# Push the AUR package joyint-jyn-bin for the published release <version> (with or without the v): the template in packaging/aur takes the release's checksums, is test-built and goes to the AUR with its .SRCINFO.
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
