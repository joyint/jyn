# Contributing

This document covers the coding conventions, testing, CI/CD pipeline, and commit message format for the Jyn repository.

For product vision and CLI design see [VISION.md](VISION.md). For technology choices and architecture see [ARCHITECTURE.md](ARCHITECTURE.md).

The product backlog lives in `.joy/` and is managed with the `joy` CLI. Run `joy` for a board overview, `joy ls` to list items, `joy show <ID>` for details.

---

## Documentation Rules

**No emoji in technical documentation.** Emoji are a runtime feature of the CLI (configurable, deactivatable). They do not belong in technical docs (vision, architecture, code comments) or commit messages. README.md and user-facing materials may use emoji sparingly for warmth.

**No ASCII diagrams.** Always use Mermaid for diagrams. This applies to architecture diagrams, flowcharts, state machines, sequence diagrams, and any other visual representation.

**No ASCII box-drawing** for architecture or flow visualizations. File tree listings (using standard `tree` output characters) are acceptable.

---

## Coding Conventions

**Fix root causes, not symptoms.** Do not add workarounds, feature flags, or conditional logic for temporary problems.

### Rust

**Edition:** 2021 (or latest stable)

**Formatting:** `rustfmt` with default settings. Always run `cargo fmt --all` before committing.

**Linting:** `clippy` at `warn` level in CI, with `#[deny(clippy::all)]` in library crates. Run `cargo clippy --workspace -- -D warnings` before pushing.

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
  as the customer has it. Only they may need infrastructure.

Infrastructure is a database, a container, a started server, the network, a
third-party service, a built binary, a browser or a display. A test that needs
any of it is an end-to-end test and drives the real product from outside. A
unit or component test never skips; an end-to-end test fails when its
environment is missing.

Test code never ships. Mocks, fakes and fixtures live in test code only, and
product code has no switch, flag or path that exists for tests. A demo is not a
test and a test is not a demo.

| Command | Runs |
|---|---|
| `just test-units` | the unit tests |
| `just test-components` | the component tests |
| `just test` | both, and prints the coverage statistics |
| `just test-end-to-end` | the end-to-end tests |
| `just check` | the static checks and `just test` |

`just check` is the gate before every push. End-to-end tests run on demand and
in the nightly CI.

In this repository the unit tests are the `#[cfg(test)]` modules in each crate's `src/`. There are no component tests; `just test-components` says so. The end-to-end tests live in `tests/end-to-end/`: the bats suite (group `bats`) drives the release build of `jyn` from a shell in a temporary directory per case, and `install/` (group `install`) builds on Linux the .deb and .rpm the release builds (`just packages`, nfpm with `packaging/linux/nfpm.yaml`) and checks their contents and a jyn run from the unpacked .deb. `just test-end-to-end` runs both, `just test-end-to-end bats <filter>` or `just test-end-to-end install` one of them. A selection that passed on exactly these inputs before is skipped, as with `just check`; `--force` runs it anyway. Every Rust run goes through cargo-nextest, which gives each case a process of its own.

---

## CI/CD

Every push and pull request triggers:

1. **Format check** -- `just fmt-check`
2. **Lint** -- `just lint`
3. **Test** -- `just test`, the unit and component tests with the coverage summary
4. **Build** -- Debug build

The end-to-end tests (`just test-end-to-end`) run nightly and on manual dispatch, never on a pull request.

Releases are triggered by Git tags (`v0.1.0`, `v1.0.0`, etc.).

Between releases, `.github/workflows/nightly.yml` builds the current `main` for the same targets every night (and on demand) and replaces the archives of one rolling prerelease with the tag `nightly`. It is for a machine that needs the current state and cannot build it. No package manager offers a nightly: it is a prerelease and its tag carries no version; the workflow checks both after every run.

**Build matrix:**

| Target | OS | Arch |
|--------|----|------|
| CLI binary | Linux, macOS, Windows | x86_64, aarch64 |

**Artifacts:**

- Standalone binaries (tar.gz, zip)
- Homebrew formula
- Cargo install: `cargo install jyn-cli`

---

## Task Runner

Use `just` (justfile) as the project task runner.

---

## Commit Messages

Use conventional commits. Format: `type(scope): description`

Types: `feat`, `fix`, `refactor`, `test`, `docs`, `chore`, `ci`

Scopes: `core`, `cli`, `docs`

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

- **Item types:** epic, story, task, bug, rework, decision, idea
- **Priority levels:** critical, high, medium, low
- **ID scheme:** JYN-0001 to JYN-FFFF (items), JYN-MS-01 to JYN-MS-FF (milestones), hex-based. Pre-existing JOT-xxxx items are kept as historical record after the rename.
- **Language:** All titles, descriptions, and comments in English
- **Status tracking:** `joy start <ID>` before coding, `joy close <ID>` after committing -- never skip
- **Implementation flow:** Comment planned solution into the item, confirm, implement, update todos
- **Checklist items:** Use "todo" (not "task") to avoid confusion with the task item type

---

## Related

Jyn is part of the [Joyint ecosystem](https://github.com/joyint/project). Shared architectural decisions (ADRs) and cross-project conventions are maintained there.
