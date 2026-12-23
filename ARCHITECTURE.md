# Jyn -- Architecture

The parts of Jyn and how they fit. Vision: [VISION.md](./VISION.md); conventions, testing and release: [CONTRIBUTING.md](./CONTRIBUTING.md).

---

## Technology Stack

Rust (edition 2021, latest stable). **clap** with **clap_complete** (CLI and shell completion), **serde** + **serde_yaml_ng** (YAML in `.jyn/`), **thiserror** (errors in `jyn-core`), **anyhow** (errors in `jyn-cli`), **rrule** (RFC 5545 recurrence). Versions are in [`Cargo.toml`](./Cargo.toml).

---

## Crates and joy-core

- **jyn-core**: the task model on top of `joy-core::Item`, recurrence, storage, configuration.
- **jyn-cli**: the `jyn` binary.
- **jyn**: an alias crate, so that `cargo install jyn` installs the same binary.

`jyn-core` depends on `joy-core` and inherits its base data model, YAML I/O and status logic. The workspace pins `joy-core = { version = "0", path = "../joy/crates/joy-core" }`: inside the umbrella the sibling checkout wins, `cargo install jyn-cli` takes the joy-core release from crates.io.

```mermaid
graph TD
    JOYCORE[joy-core<br/>data model, YAML I/O, status logic,<br/>deps, validation, ID generation, git]

    JYNCORE[jyn-core<br/>extends Item with recurrence,<br/>RRULE, todo-specific logic]
    JYNCLI[jyn-cli<br/>personal todo CLI]

    JOYCORE --> JYNCORE
    JYNCORE --> JYNCLI
```

---

## Recurrence (RRULE)

Recurring tasks are stored as iCalendar RRULE strings (RFC 5545), so a future CalDAV bridge needs no format conversion. The `rrule` crate computes the next occurrence (time zones, DST, leap years); closing an occurrence rolls the task forward to the next one.

| Pattern | RRULE |
|---------|-------|
| Every day | `FREQ=DAILY` |
| Every weekday | `FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR` |
| Every 2 weeks | `FREQ=WEEKLY;INTERVAL=2` |
| First of every month | `FREQ=MONTHLY;BYMONTHDAY=1` |
| Every year | `FREQ=YEARLY` |

---

## Repository Structure

```
jyn/
├── crates/
│   ├── jyn-core/          # task model, recurrence, storage, config
│   ├── jyn-cli/           # the jyn binary (src/lib.rs, src/commands/)
│   └── jyn/               # alias crate for `cargo install jyn`
├── docs/user/Tutorial.md  # the tutorial, also `jyn tutorial`
├── packaging/linux/       # .deb and .rpm (nfpm)
├── tests/end-to-end/      # bats against the release build, install/
├── .github/workflows/     # CI, nightly, release, AUR, publish
└── justfile               # task runner
```

---

## Data Format

All data lives in `.jyn/items/*.yaml`, one file per task, in the same conventions as joy-core items (`JOY-01CA-FA - ADR: YAML over SQLite for data storage`). Files are human-readable, diffable, and mergeable with standard Git tools. jyn finds its `.jyn/` the way Git finds a repository: from the current directory upward.

### YAML schema evolution

The `.jyn/config.yaml` contains a `version` field (currently `1`). Schema evolution rules:

- **New fields** are always optional with sensible defaults. Old files work without migration.
- **Fields are never renamed or removed**, only deprecated and ignored.
- **Incompatible schema changes** increment the version. Jyn detects the old version, migrates automatically on the next write, and updates the version field.
- **Newer format, older tool**: if Jyn encounters a version higher than it understands, it refuses to operate with a clear error message suggesting an update.

No incompatible change has happened yet; jyn has no migration code.

---

## Configuration

Jyn has its own config layer, `jyn-core::config`, independent of joy's because its settings surface is much smaller.

| Layer            | Path                                                      | Purpose                                    |
| ---------------- | --------------------------------------------------------- | ------------------------------------------ |
| code defaults    | `Config::default()`                                       | Always present, sets every field           |
| personal global  | `$XDG_CONFIG_HOME/jyn/config.yaml` (else `~/.config/...`) | Per-user preference across all projects    |
| project-local    | `<cwd>/.jyn/config.yaml`                                  | Per-project override, committable          |

The layers merge lowest first. Unlike the task store, the local layer is the `.jyn/` in the current directory only; it is not looked up in parent directories.

Both `Config` and `OutputConfig` carry `#[serde(deny_unknown_fields)]`, and `jyn config set` validates the merged result before it writes, so a typo like `outpt.fortune` is rejected with a schema-derived hint.

`jyn config set` writes to: the explicit `--global` or `--local`; else the local file if `.jyn/` exists in the current directory; else the global file if it exists; else it fails and names both flags. It never creates a `.jyn/` on its own.

---

## Performance Targets

- `jyn add`: <100ms (quick capture must feel instant)
- `jyn ls`: <30ms for unfiltered list
- `jyn done`: <100ms including recurrence calculation
- Recurrence computation: <10ms for 100 recurring todos
- Binary size: <5MB

---

## Licensing

All crates are MIT-licensed. Every source file carries an SPDX license header.

---

## Key Design Decisions

Decisions are Joy decision items. The ones Jyn inherits from joy-core:

- `JOY-01CA-FA - ADR: YAML over SQLite for data storage`
- `JOY-01CE-88 - ADR: VCS abstraction layer`
- `JOY-01CF-48 - ADR: YAML-aware merge strategy for conflict resolution`

Open-core licensing and the other ecosystem-wide decisions live in the Joyint umbrella project.
