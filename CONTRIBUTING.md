# Contributing

How we develop and deliver Jyn. Vision: [VISION.md](VISION.md); architecture: [ARCHITECTURE.md](ARCHITECTURE.md).

## How We Work

Every change is tied to a Joy item (`joy add`, `joy start <ID>`, commit with the item id, `joy close <ID>`; see [Backlog Workflow](#backlog-workflow)). Work on a branch, run `just check`, open a pull request against `main`.

Use `just` (justfile) as the project task runner.

---

## Documentation Rules

**No emoji in technical documentation.** Emoji are a runtime feature of the CLI (configurable, deactivatable). They do not belong in technical docs (vision, architecture, code comments) or commit messages. README.md and user-facing materials may use emoji sparingly for warmth.

**No ASCII diagrams.** Always use Mermaid for diagrams. This applies to architecture diagrams, flowcharts, state machines, sequence diagrams, and any other visual representation.

**No ASCII box-drawing** for architecture or flow visualizations. File tree listings (using standard `tree` output characters) are acceptable.

---

## Coding Conventions

**Comments explain function.** A comment says what the code does where the code does not show it, as briefly as possible. History, reasons for decisions, dates, names and Joy item ids do not belong there; `git blame` leads to the item. `just check` enforces this for ids, names and dates. No Joy item id in text a user sees.

**Fix root causes, not symptoms.** Do not add workarounds, feature flags, or conditional logic for temporary problems.

**Comments explain function.** A comment says what the code does where the code does not show it, as briefly as possible. History, reasons for decisions, dates, names and Joy item ids do not belong there; `git blame` leads to the item.

### Rust

**Edition:** 2021 (or latest stable)

**Formatting:** `rustfmt` with default settings. Always run `just fmt` before committing.

**Linting:** `clippy` with `-D warnings` (`just lint`), with `#[deny(clippy::all)]` in library crates.

**Naming:**

- Types: `PascalCase`
- Functions/methods: `snake_case`
- Constants: `SCREAMING_SNAKE_CASE`
- Crate names: `jyn-core`, `jyn-cli` (kebab-case)
- Module names: `snake_case`

**Error handling:**

- `jyn-core` uses `thiserror` enums -- every error type is explicit and matchable
- `jyn-cli` uses `anyhow` for convenient error propagation to the user
- No `unwrap()` or `expect()` in library code. Allowed in tests and in CLI `main()` only.

**Dependencies:** Minimize. Every new dependency must justify its inclusion. Prefer stdlib and well-maintained crates with few transitive dependencies.

---

## License Headers

Every source file must start with a license header using [SPDX](https://spdx.dev/learn/handling-license-info/) format.

```rust
// Copyright (c) 2026 Joydev GmbH (joydev.com)
// SPDX-License-Identifier: MIT
```

The header goes on the first line of the file, before any `#![...]` attributes, imports, or code. One blank line separates the header from the rest of the file.

---

## Testing

There are three kinds of tests and they are never mixed.

- **Unit tests** check small things: a function, a module, a single graphical
  component. They need NO INFRASTRUCTURE.
- **Component tests** check the interfaces of the product, without a graphical
  surface. Whatever lies beyond the interface is a mock that lives in test
  code. They need NO INFRASTRUCTURE.
- **End-to-end tests** act as the user and check the product complete, exactly
  as the customer has it. Only they may need infrastructure: a database, a
  container, a started server, the network, a third-party service, a built
  binary, a browser or a display.

A test that needs any of it is an end-to-end test and drives the real product from outside. A unit or component test never skips; an end-to-end test fails when its
environment is missing. Every test recipe runs as an invented person: a home of its own, none of your accounts, keys or settings, and forge tokens that are none. A test that needs a repository or a forge runs against a stand-in at an invented address, never a real one. Test code never ships. Mocks, fakes and fixtures live
in test code only, and product code has no switch, flag or path that exists
for tests. A demo is not a test and a test is not a demo.

| Command | Runs |
|---|---|
| `just check` | format check, lint, the static guards, the unit and component tests |
| `just test-units` | the unit tests |
| `just test-components` | the component tests |
| `just test` | unit and component tests, with the coverage statistics |
| `just test-end-to-end [group]` | the end-to-end tests: all, or one group |

**Workflow.** Three depths, each for its moment. While you iterate, run
`just check`: it is fast, needs no infrastructure and is the gate before every
push. CI runs the same checks on every pull request. The complete end-to-end
chain (`just test-end-to-end`) must be green before anything is handed on for
validation by people, so validation never finds what an end-to-end test would
have shown; the nightly run does it on `main` every night and answers whether a
release would be possible right now.

**In this repository** `just check` also syncs the tutorial copy. `just check`
and `just test-end-to-end` pass at once when exactly these inputs passed
before (for the end-to-end tests: this selection, `all`, `bats` or
`install`); `--force` runs them anyway. Unit tests are the `#[cfg(test)]`
modules in `src/`; there are no component tests. End-to-end groups, in
`tests/end-to-end/`:

| Group | Needs |
|---|---|
| `bats` | bats; drives the release build of `jyn` from a shell (a bats `--filter` narrows it) |
| `install` | installs jyn as a customer does. Windows: winget. Elsewhere: the installer script, fresh and as `jyn update`, against a local release; on Linux also nfpm, dpkg-deb, rpm (builds and checks the .deb and .rpm) |
| `release` | bats, jq; `just release` and `just distribute` against a local `origin`, joy, cargo, gh and crates.io stood in |

## Development workflow

### Branching model

`main` is always the newest state; every change arrives in it by pull request.

A branch `integration` marks the commit that is currently being validated, together with the other Joyint products, before a release. The maintainers' tooling moves it; nobody commits on it, and it only moves forward.

A fix for something found during validation branches off `integration` and goes by pull request into `main`, merged with a merge commit, never squashed, so the fix commit stays reachable from `integration`.

### Release process

Each test depth has its moment:

- **While you work.** `just check` is the gate before every push.
- **Pull request.** CI runs the same checks (format check, lint, `just test` and a build). The end-to-end tests never run on a pull request.
- **Before validation.** The complete end-to-end chain (`just test-end-to-end`, groups `bats` and `install`) must be green before anything is handed on for validation by people, so validation never finds what an end-to-end test would have shown. Validation happens on the maintainers' integration environment, together with the other Joyint products.
- **Nightly.** On GitHub's runners CI runs every test on Linux, macOS and Windows on `main` every night: the unit tests and the end-to-end groups `bats` and `install`; the group `release` runs on Linux. So it answers whether a release would be possible right now on every system jyn ships for. A case that cannot run on a system says so with a skip that names the reason.
- **Release.** Only from a validated state. Jyn ships as crates, binaries and packages and is not deployed; how a release is cut is described under "CI/CD and Release" below.
- **Hotfix (exception).** A precise fix into a validated, tested state may be released after `just check` alone.

## CI/CD and Release

CI (`.github/workflows/ci.yaml`) runs format check, lint, `just test` and a build for every push to `main` and every pull request, and `just test-end-to-end` every night and on manual dispatch. The end-to-end tests never run on a pull request.

Releases are cut from the branch `integration`: the state that passed every automated test and was validated. `main` may be ahead of it.

1. `git switch integration && git pull --ff-only`
2. `just release minor --dry-run` (or `patch`, `major`; a prerelease as a second word: `just release minor rc1`): only the overview, the old and the new version and the closed items the release holds. It changes nothing.
   `just release minor --test-run` goes further: it takes every step here, publishes nothing and puts the checkout back as it was.
3. `just release minor`: shows the same overview, asks once and does exactly that. It tests nothing and updates no third-party dependency. It commits joy's generated files (`.joy/`), writes the new version into the version files, refreshes the workspace's own entries in `Cargo.lock`, packages and verifies the crates (`cargo publish --dry-run`), records the release and tags it, pushes `integration` and the tag, creates the release on the forge. A release is made of closed items: without any since the last one there is none.
   `just release minor --force` asks nothing. Until the release is recorded, a failure puts the checkout back.
4. The tag starts `.github/workflows/release.yml`, which builds the binaries for Linux, macOS and Windows, the installers, the Homebrew formula and the .deb and .rpm and attaches them to the release. It goes no further.
5. Once that build is green: `just distribute`. It shows which version goes to which channel and what is not possible yet, asks for each one and starts only what is confirmed: crates.io (uploaded from here, from the tag and never from the checkout), winget, Homebrew, the AUR and packages.joyint.com/jyn for apt and dnf (each a run of `.github/workflows/distribute.yml`). `--dry-run` only shows, `just distribute <version>` names an older version; a channel that has a newer one refuses it. A red build blocks every channel, crates.io included. The crates wait until the ones of joy and crypt that this version was built with are on crates.io: with an older one there, jyn would be checked against that. A prerelease goes to crates.io only.
6. After the release: merge `integration` into `main` with a merge commit, then update the third-party dependencies on `main`, committed only when `just check` stays green.

**A step failed.** Put the cause right and run `just release` again: a tagged commit is only published again. Run `just distribute` again as well: crates already on crates.io are skipped, and a channel that was served is not offered again. `just release` stops with one line when the checkout is not on `integration`, when `origin` has no `integration`, or when the local `integration` is behind `origin/integration`.

**Fixes during validation** branch off `integration` and are merged into `main` with a merge commit, never squashed. Every release draws a new version, a hotfix too.

**Tests.** `just test-end-to-end release` runs `just release` and `just distribute` against a local `origin`, with joy, cargo, gh and crates.io stood in. Only a real release shows crates.io, the forge, the tag build and the runs of `distribute.yml`.

Between releases, `.github/workflows/nightly.yml` builds the current `main` for the same targets every night when `main` moved (and on demand), and `.github/workflows/integration-build.yml` builds the commit the project's integration pins. Both keep the archives as artifacts of the run, one per platform (`jyn-nightly-<target>`, `jyn-integration-<target>`), for 90 days. Signed in to GitHub, download them from the Artifacts section of the run's page, or with `gh run download <run-id> -R joyint/jyn -n <name>`. The integration build also carries the installers of a release, `jyn-integration-installers`: both scripts and the .msi. Nothing is published.

## Commit Messages

Use conventional commits. Format: `type(scope): description`

Types: `feat`, `fix`, `refactor`, `test`, `docs`, `chore`, `ci`

Scopes: `core`, `cli`, `docs`

Every commit references a Joy item id, or `[no-item]` for infrastructure commits without one.

Examples:

```
feat(core): add RRULE recurrence support
fix(cli): handle completed recurring todos correctly
test(core): add roundtrip tests for todo serialization
```

No emoji in commit messages.

---

## Versioning

All crates in the workspace share the same version and are bumped together, following [Semantic Versioning](https://semver.org/).

Before 1.0 (0.x releases), breaking changes to commands and flags are permitted. After 1.0:

- **Patch** (1.0.0 to 1.0.1): bugfixes only, no CLI changes
- **Minor** (1.0.x to 1.1.0): new commands/flags allowed, deprecated commands show a warning with a hint to the replacement
- **Major** (1.x to 2.0): deprecated commands may be removed

---

## Backlog Workflow

The product backlog is managed with Joy (the `joy` CLI). Key conventions:

- **Item types:** epic, story, task, bug, rework, decision, idea, job
- **Priority levels:** critical, high, medium, low
- **ID scheme:** JYN-0001 to JYN-FFFF (items), JYN-MS-01 to JYN-MS-FF (milestones), hex-based. Pre-existing JOT-xxxx items are kept as historical record after the rename.
- **Language:** All titles, descriptions, and comments in English
- **Status tracking:** `joy start <ID>` before coding, `joy close <ID>` after committing -- never skip
- **Implementation flow:** Comment planned solution into the item, confirm, implement, update todos
- **Checklist items:** Use "todo" (not "task") to avoid confusion with the task item type

---

## Related

Jyn is part of the [Joyint ecosystem](https://github.com/joyint). Shared decisions and cross-project conventions are kept by the maintainers.
