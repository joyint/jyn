// Copyright (c) 2026 Joydev GmbH (joydev.com)
// SPDX-License-Identifier: MIT

mod color;
mod commands;
mod complete;

use std::io::IsTerminal;
use std::path::Path;

use anyhow::{Context, Result};
use chrono::Local;
use clap::{CommandFactory, Parser};
use clap_complete::engine::ArgValueCompleter;
use joy_core::model::item::Priority;

use joy_core::when::{self, LabelMode, Role, Urgency, When};
use jyn_core::display;
use jyn_core::model::Task;
use jyn_core::storage;

#[derive(Parser)]
#[command(
    name = "jyn",
    version,
    about = "Personal task manager",
    infer_subcommands = true
)]
struct Cli {
    /// Colorize output.
    #[arg(
        long,
        value_enum,
        global = true,
        default_value_t = color::ColorChoice::Auto,
        hide_possible_values = true
    )]
    color: color::ColorChoice,

    /// Use compact labels. Also via JYN_SHORT.
    #[arg(long, global = true)]
    short: bool,

    /// Run as if jyn was started in <PATH>
    #[arg(
        short = 'w',
        long = "working-dir",
        global = true,
        value_name = "PATH",
        value_hint = clap::ValueHint::DirPath,
        env = "JYN_WORKING_DIR"
    )]
    working_dir: Option<std::path::PathBuf>,

    /// Ls-style flags usable without typing 'ls': `jyn -a`, `jyn --sort
    /// title`, `jyn --tag work`, and so on.
    #[command(flatten)]
    ls: LsArgs,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(clap::Subcommand)]
enum Commands {
    /// Add a new task
    Add(AddArgs),
    /// List open tasks
    Ls(LsArgs),
    /// Show the full details of a task
    Show(ShowArgs),
    /// Modify a task
    Edit(EditArgs),
    /// Assign a task to a member
    Assign(AssignArgs),
    /// Mark a task as done
    #[command(aliases = ["done", "c"])]
    Close(IdArgs),
    /// Reopen a closed task
    Reopen(IdArgs),
    /// Archive a task (local only)
    Archive(IdArgs),
    /// Restore an archived task
    Unarchive(IdArgs),
    /// Remove a task
    Rm(RmArgs),
    /// Read, inspect, or write jyn config
    Config(commands::config::ConfigArgs),
    /// Show the jyn tutorial (use -i to browse chapter by chapter)
    Tutorial(commands::tutorial::TutorialArgs),
    /// Update jyn, or show the command that upgrades it where it was installed
    Update(commands::update::UpdateArgs),
    /// Generate shell completions
    Completions(commands::completions::CompletionsArgs),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
enum PriorityArg {
    Low,
    Medium,
    High,
    Critical,
    Extreme,
}

impl PriorityArg {
    fn into_core(self) -> Priority {
        match self {
            PriorityArg::Low => Priority::Low,
            PriorityArg::Medium => Priority::Medium,
            PriorityArg::High => Priority::High,
            PriorityArg::Critical => Priority::Critical,
            PriorityArg::Extreme => Priority::Extreme,
        }
    }
}

#[derive(clap::Args)]
struct AddArgs {
    /// Until: a date, an instant, or a word like tomorrow, fri, +3d.
    #[arg(long)]
    until: Option<String>,

    /// Priority.
    #[arg(
        short,
        long,
        visible_alias = "prio",
        value_enum,
        hide_possible_values = true
    )]
    priority: Option<PriorityArg>,

    /// Tag (repeatable).
    #[arg(short, long = "tag", add = ArgValueCompleter::new(complete::complete_tag))]
    tags: Vec<String>,

    /// Description.
    #[arg(short = 'd', long = "desc", alias = "description")]
    description: Option<String>,

    /// Assignee (e-mail).
    #[arg(short = 'a', long, alias = "assignee")]
    assign: Option<String>,

    /// Recurrence rule (RFC 5545 RRULE body, e.g. "FREQ=WEEKLY;BYDAY=MO").
    #[arg(long)]
    recur: Option<String>,

    /// Task title. Quoting is only needed for shell metacharacters.
    #[arg(num_args = 1..)]
    title: Vec<String>,
}

#[derive(clap::Args)]
struct ShowArgs {
    /// Task ID (short `A1` or full `TODO-00A1-EA`).
    #[arg(add = ArgValueCompleter::new(complete::complete_task_id))]
    id: String,
}

#[derive(clap::Args)]
struct EditArgs {
    /// Task ID (short `A1` or full `TODO-00A1-EA`).
    #[arg(add = ArgValueCompleter::new(complete::complete_task_id))]
    id: String,

    /// Replace the title.
    #[arg(long)]
    title: Option<String>,

    /// Set until: a date, an instant, or a word like tomorrow, fri, +3d.
    #[arg(long)]
    until: Option<String>,

    /// Clear until.
    #[arg(long, conflicts_with = "until")]
    no_until: bool,

    /// Set priority.
    #[arg(
        short,
        long,
        visible_alias = "prio",
        value_enum,
        hide_possible_values = true
    )]
    priority: Option<PriorityArg>,

    /// Add a tag (repeatable).
    #[arg(long = "add-tag", add = ArgValueCompleter::new(complete::complete_tag))]
    add_tags: Vec<String>,

    /// Remove a tag (repeatable).
    #[arg(long = "remove-tag", add = ArgValueCompleter::new(complete::complete_tag))]
    remove_tags: Vec<String>,

    /// Replace the description.
    #[arg(short = 'd', long = "desc", alias = "description")]
    description: Option<String>,

    /// Clear the description.
    #[arg(
        long = "no-desc",
        alias = "no-description",
        conflicts_with = "description"
    )]
    no_description: bool,

    /// Add an assignee (repeatable).
    #[arg(short = 'a', long, alias = "assignee")]
    assign: Vec<String>,

    /// Remove an assignee (repeatable).
    #[arg(long, alias = "unassignee")]
    unassign: Vec<String>,

    /// Set the recurrence rule (RFC 5545 RRULE body, e.g. "FREQ=WEEKLY").
    #[arg(long)]
    recur: Option<String>,

    /// Clear the recurrence rule.
    #[arg(long, conflicts_with = "recur")]
    no_recur: bool,
}

#[derive(clap::Args)]
struct AssignArgs {
    /// Task ID (short `A1` or full `TODO-00A1-EA`).
    #[arg(add = ArgValueCompleter::new(complete::complete_task_id))]
    id: String,
    /// Member (e-mail).
    member: String,
}

#[derive(clap::Args)]
struct IdArgs {
    /// Task ID (short `A1` or full `TODO-00A1-EA`).
    #[arg(add = ArgValueCompleter::new(complete::complete_task_id))]
    id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum, Default)]
enum SortMode {
    /// What-should-I-do-next: urgency then priority (default).
    #[default]
    Smart,
    /// Creation order, oldest first.
    Created,
    /// Last-updated first.
    Updated,
    /// Priority only (extreme first).
    Priority,
    /// Until ascending, no-date tasks at the end.
    Until,
    /// Alphabetical by title.
    Title,
}

#[derive(clap::Args, Default)]
struct LsArgs {
    /// Include closed and archived tasks.
    #[arg(short, long)]
    all: bool,

    /// Show only closed tasks.
    #[arg(long)]
    closed: bool,

    /// Show only archived tasks (normally hidden).
    #[arg(long)]
    archived: bool,

    /// Filter by until (today includes overdue).
    #[arg(long)]
    until: Option<String>,

    /// Filter by tag (repeatable, AND).
    #[arg(short, long = "tag", add = ArgValueCompleter::new(complete::complete_tag))]
    tags: Vec<String>,

    /// Sort order.
    #[arg(
        long,
        value_enum,
        default_value_t = SortMode::Smart,
        hide_possible_values = true
    )]
    sort: SortMode,

    /// Reverse the sort direction.
    #[arg(short = 'r', long)]
    reverse: bool,
}

#[derive(clap::Args)]
struct RmArgs {
    /// Task ID (short `A1` or full `TODO-00A1-EA`)
    #[arg(add = ArgValueCompleter::new(complete::complete_task_id))]
    id: String,
}

/// Welcome block shown when no tasks exist yet. Keeps the jyn flavour
/// (personal, minimal) - no wizard, just version plus a handful of
/// example commands so a fresh user has something to copy.
fn print_welcome(root: &Path) {
    println!();
    println!(
        "  {}",
        color::label(&format!("jyn {}", env!("CARGO_PKG_VERSION")))
    );
    println!();
    println!("  No tasks yet. Try:");
    println!("    jyn add \"Review the release notes\" --tag work");
    println!("    jyn add \"Call Lisa\" --tag personal --prio high");
    println!("    jyn ls");
    println!("    jyn done 1");
    println!("    jyn --help");
    println!();
    // Tell a first-time user where their tasks will live, since the list
    // footer (which normally shows this) is absent when there are none.
    // The directory exists when an empty workspace was found above the
    // cwd; otherwise the first `jyn add` will create it here.
    let jyn = storage::jyn_dir(root);
    let loc = color::inactive(&abbreviate_home(&jyn));
    if jyn.is_dir() {
        println!("  {} {loc}", color::label("Workspace:"));
    } else {
        println!("  {} {loc}", color::label("New tasks go to:"));
    }
    println!();
    println!("  Docs: https://joyint.com/en/jyn/docs");
    println!();
}

/// Rewrite `jyn <cmd...> help` to `jyn <cmd...> --help` so users
/// coming from AWS/gcloud-style CLIs (where `help` is a subcommand at
/// every level) get the expected behaviour. The rewrite is
/// conservative: it only fires when the trailing `help` follows a
/// chain of valid clap subcommands. This way positional arguments
/// that happen to be the literal string `help` (e.g. `jyn add "help"`)
/// are not stolen. Ported from joy's rewrite_trailing_help.
fn rewrite_trailing_help(mut args: Vec<String>, root: &clap::Command) -> Vec<String> {
    if args.last().map(|s| s.as_str()) != Some("help") {
        return args;
    }
    let mut current = root;
    let mut idx = 1;
    let last = args.len() - 1;
    while idx < last {
        match current.find_subcommand(&args[idx]) {
            Some(sub) => {
                current = sub;
                idx += 1;
            }
            None => return args,
        }
    }
    if idx == last {
        args[last] = "--help".to_string();
    }
    args
}

pub fn run() -> Result<()> {
    // Serves dynamic completions when COMPLETE=<shell> is set. Must run
    // before any parsing; returns early in that case so the shell only
    // sees the candidate list.
    clap_complete::CompleteEnv::with_factory(Cli::command).complete();
    let raw: Vec<String> = std::env::args().collect();
    let cli = Cli::parse_from(rewrite_trailing_help(raw, &Cli::command()));
    color::init(cli.color);

    let mode = if cli.short || std::env::var_os("JYN_SHORT").is_some() {
        LabelMode::Short
    } else {
        LabelMode::Long
    };

    // Resolve the workspace root. Without -w, walk up from the current
    // directory to the nearest .jyn/ (like git) so a subdirectory shares
    // the workspace above it, and fall back to the cwd so a first
    // `jyn add` creates .jyn/ right here. With -w, use that path
    // verbatim and skip the walk-up: it lets the user pin the workspace
    // to a subdirectory (and create a fresh .jyn/ there) even when a
    // parent already has one — the whole point of the flag.
    let root = if let Some(ref path) = cli.working_dir {
        let canon = std::fs::canonicalize(path)
            .map_err(|e| anyhow::anyhow!("--working-dir {}: {e}", path.display()))?;
        if !canon.is_dir() {
            anyhow::bail!("--working-dir {}: not a directory", canon.display());
        }
        std::env::set_current_dir(&canon)
            .map_err(|e| anyhow::anyhow!("--working-dir {}: {e}", canon.display()))?;
        canon
    } else {
        let cwd = std::env::current_dir().context("cannot read current directory")?;
        storage::find_workspace_root(&cwd).unwrap_or(cwd)
    };

    match cli.command {
        Some(Commands::Add(args)) => run_add(&root, args, mode)?,
        Some(Commands::Ls(args)) => run_ls(&root, &args, mode)?,
        None => run_ls(&root, &cli.ls, mode)?,
        Some(Commands::Show(args)) => run_show(&root, &args.id, mode)?,
        Some(Commands::Edit(args)) => run_edit(&root, args, mode)?,
        Some(Commands::Assign(args)) => run_assign(&root, &args.id, &args.member)?,
        Some(Commands::Close(args)) => run_close(&root, &args.id)?,
        Some(Commands::Reopen(args)) => run_reopen(&root, &args.id)?,
        Some(Commands::Archive(args)) => run_archive(&root, &args.id)?,
        Some(Commands::Unarchive(args)) => run_unarchive(&root, &args.id)?,
        Some(Commands::Rm(args)) => run_rm(&root, &args.id)?,
        Some(Commands::Config(args)) => commands::config::run(args)?,
        Some(Commands::Tutorial(args)) => commands::tutorial::run(args)?,
        Some(Commands::Update(args)) => commands::update::run(args)?,
        Some(Commands::Completions(args)) => {
            let mut cmd = Cli::command();
            commands::completions::run(args, &mut cmd)?;
        }
    }

    if std::io::stdout().is_terminal() {
        let cfg = jyn_core::config::load_config();
        if cfg.output.fortune {
            if let Some(text) =
                joy_core::fortune::fortune(cfg.output.fortune_category.as_ref(), 0.2)
            {
                eprintln!("\n\x1b[2m{text}\x1b[0m");
            }
        }
    }

    Ok(())
}

/// What a person typed as `--until`, read in their local time: a day (or a
/// word for one) stays a day, a time typed is that moment (JOY-02E9-C5).
fn read_until(input: &str, today: chrono::NaiveDate) -> Result<When> {
    when::read_in(input, today, &Local).map_err(anyhow::Error::msg)
}

/// The local day a value is on, for the urgency label and the buckets.
fn until_day(when: When) -> chrono::NaiveDate {
    when.local_date()
}

fn run_add(root: &Path, args: AddArgs, mode: LabelMode) -> Result<()> {
    let title = args.title.join(" ");
    if title.trim().is_empty() {
        anyhow::bail!("title must not be empty");
    }

    let today = Local::now().date_naive();
    let until = match args.until.as_deref() {
        Some(s) => Some(read_until(s, today)?),
        None => None,
    };

    let id = storage::next_id(root, &title).context("generating next ID")?;
    let mut task = Task::new(id.clone(), title.clone());
    if let Some(p) = args.priority {
        task.item.priority = p.into_core();
    }
    if !args.tags.is_empty() {
        task.item.tags = args.tags.clone();
    }
    task.item.description = args.description.clone();
    if let Some(member) = args.assign.clone() {
        task.item.assignees.push(joy_core::model::item::Assignee {
            member: member.into(),
            capabilities: Vec::new(),
        });
    }
    task.item.until = until;
    if let Some(input) = args.recur.as_deref() {
        let rrule = jyn_core::recurrence::parse_input(input).map_err(anyhow::Error::msg)?;
        task.recurrence = Some(rrule);
    }

    storage::save_task(root, &task).context("saving task")?;

    let all = storage::load_tasks(root).unwrap_or_default();
    let full_ids: Vec<&str> = all.iter().map(|t| t.item.id.as_str()).collect();
    let labels = display::format_ids(&full_ids);
    let label = all
        .iter()
        .zip(labels.iter())
        .find_map(|(t, l)| (t.item.id == id).then_some(l.as_str()))
        .unwrap_or("");

    let mut line = format!(
        "{} {}  {}",
        color::success("added"),
        color::id(label),
        title
    );
    if let Some(p_label) = priority_label(&task.item.priority, mode) {
        line.push_str(&format!(
            "  {}",
            colored_priority(&task.item.priority, p_label)
        ));
    }
    if let Some(d) = until {
        let (label_until, sev) = when::render_when(d.local_date(), today, mode);
        line.push_str(&format!("  {}", colored_until(&label_until, sev)));
    }
    if let Some(rule) = task.recurrence.as_deref() {
        line.push_str(&format!("  {}", color::info(rule)));
    }
    if !args.tags.is_empty() {
        line.push_str(&format!("  {}", render_tags(&args.tags)));
    }
    println!("{line}");
    Ok(())
}

/// One row of the ls table: a live task, or a completed occurrence of
/// a recurring series rendered as read-only history (JYN-000A-B1).
enum LsRow<'a> {
    Task(&'a Task),
    Occurrence {
        id: String,
        until: When,
        title: String,
    },
}

fn run_ls(root: &Path, args: &LsArgs, mode: LabelMode) -> Result<()> {
    let today = Local::now().date_naive();
    let until_filter = match args.until.as_deref() {
        Some(s) => Some(when::parse_when(s, today).map_err(anyhow::Error::msg)?),
        None => None,
    };

    let tasks = storage::load_tasks(root).context("loading tasks")?;

    // First-time user: no tasks at all. Print a welcome block instead of
    // the terse "No open tasks" line, so the user sees version and a
    // handful of useful next commands.
    if tasks.is_empty() {
        print_welcome(root);
        return Ok(());
    }

    let mut filtered: Vec<&Task> = tasks
        .iter()
        .filter(|t| {
            // Visibility rules for status/archive:
            //   default:      active + closed, archived hidden
            //   --all:        everything
            //   --closed:     only closed (and not archived)
            //   --archived:   only archived
            if args.archived {
                return t.archived;
            }
            if args.closed {
                return matches!(t.item.status, joy_core::model::item::Status::Closed)
                    && !t.archived;
            }
            if args.all {
                return true;
            }
            !t.archived
        })
        .filter(|t| match until_filter {
            None => true,
            // 'today' includes overdue, anything else is exact-match.
            // Compare on the local day, so an instant matches the day it
            // falls on for the person.
            Some(d) if d.local_date() == today => {
                t.item.until.is_some_and(|td| td.local_date() <= today)
            }
            Some(d) => t
                .item
                .until
                .is_some_and(|td| td.local_date() == d.local_date()),
        })
        .filter(|t| {
            args.tags
                .iter()
                .all(|want| t.item.tags.iter().any(|h| h == want))
        })
        .collect();

    // Sort per the user's requested mode. The smart default floats the
    // what-should-I-do-next task to the top; alternative modes sort by
    // a single dimension. --reverse flips the direction.
    apply_sort(&mut filtered, args.sort, args.reverse, today);

    // Completed occurrences of recurring series, shown in the closed views.
    // Collected from all tasks (the series itself stays open/advancing, so
    // it is not in `filtered`). See JOT-000A / JYN-000A-B1.
    let occurrences = if args.closed || args.all {
        collect_occurrences(&tasks, args)
    } else {
        Vec::new()
    };

    // One table for everything: occurrence-history rows slot in behind
    // the closed tasks (the smart sort keeps archived last), so history
    // reads as a run of struck rows instead of a second table with its
    // own frame and footer. JYN-0010-CA.
    let occ_count = occurrences.len();
    let mut rows: Vec<LsRow> = filtered.iter().map(|t| LsRow::Task(t)).collect();
    let insert_at = rows
        .iter()
        .position(|r| matches!(r, LsRow::Task(t) if t.archived))
        .unwrap_or(rows.len());
    for (i, (id, until, title)) in occurrences.into_iter().enumerate() {
        rows.insert(insert_at + i, LsRow::Occurrence { id, until, title });
    }

    if rows.is_empty() {
        println!("No open tasks. Add one with: jyn add \"<title>\"");
        return Ok(());
    }

    // Collision-aware short labels for task rows; occurrence rows carry
    // their own `#N@DATE` addressing and bypass format_ids.
    let task_ids: Vec<&str> = rows
        .iter()
        .filter_map(|r| match r {
            LsRow::Task(t) => Some(t.item.id.as_str()),
            LsRow::Occurrence { .. } => None,
        })
        .collect();
    let task_labels = display::format_ids(&task_ids);
    let mut task_labels_iter = task_labels.iter();
    let labels: Vec<String> = rows
        .iter()
        .map(|r| match r {
            LsRow::Task(_) => task_labels_iter.next().cloned().unwrap_or_default(),
            LsRow::Occurrence { id, .. } => id.clone(),
        })
        .collect();

    let show_prio = rows.iter().any(|r| match r {
        LsRow::Task(t) => priority_label(&t.item.priority, mode).is_some(),
        LsRow::Occurrence { .. } => false,
    });
    let show_until = rows.iter().any(|r| match r {
        LsRow::Task(t) => t.item.until.is_some(),
        LsRow::Occurrence { .. } => true,
    });
    let show_desc = rows.iter().any(|r| match r {
        LsRow::Task(t) => t.item.description.as_deref().is_some_and(|s| !s.is_empty()),
        LsRow::Occurrence { .. } => false,
    });
    let show_assignee = rows.iter().any(|r| match r {
        LsRow::Task(t) => !t.item.assignees.is_empty(),
        LsRow::Occurrence { .. } => false,
    });
    let show_tags = rows.iter().any(|r| match r {
        LsRow::Task(t) => !t.item.tags.is_empty(),
        LsRow::Occurrence { .. } => false,
    });

    let prio_labels: Vec<&'static str> = rows
        .iter()
        .map(|r| match r {
            LsRow::Task(t) => priority_label(&t.item.priority, mode).unwrap_or(""),
            LsRow::Occurrence { .. } => "",
        })
        .collect();

    // Until cells render at date-level (a time-bearing value is shown in `jyn
    // show`). Tasks get severity coloring; occurrence rows show the
    // completed occurrence's date with no severity (the past is not
    // "overdue"), dimmed in the print loop below.
    let until_labels: Vec<(String, Option<Urgency>)> = rows
        .iter()
        .map(|r| match r {
            LsRow::Task(t) => match t.item.until {
                Some(d) => {
                    let (label, sev) = when::render_when(until_day(d), today, mode);
                    (label, Some(sev))
                }
                None => (String::new(), None),
            },
            LsRow::Occurrence { until, .. } => (until.local_date().to_string(), None),
        })
        .collect();
    let assignee_labels: Vec<String> = rows
        .iter()
        .map(|r| match r {
            LsRow::Task(t) => t
                .item
                .assignees
                .iter()
                .map(|a| a.member.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            LsRow::Occurrence { .. } => String::new(),
        })
        .collect();
    let desc_labels: Vec<String> = rows
        .iter()
        .map(|r| match r {
            LsRow::Task(t) => match t.item.description.as_deref() {
                Some(s) if !s.is_empty() => s.chars().count().to_string(),
                _ => String::new(),
            },
            LsRow::Occurrence { .. } => String::new(),
        })
        .collect();
    // Tags: plain space-separated, no '#' - TAGS column sits rightmost.
    let tag_labels: Vec<String> = rows
        .iter()
        .map(|r| match r {
            LsRow::Task(t) => t.item.tags.join(" "),
            LsRow::Occurrence { .. } => String::new(),
        })
        .collect();

    let id_width = labels.iter().map(|s| s.len()).max().unwrap_or(2).max(2);
    let prio_header = match mode {
        LabelMode::Long => "PRIORITY",
        LabelMode::Short => "PRIO",
    };
    let prio_width = if show_prio {
        prio_labels
            .iter()
            .map(|s| s.len())
            .max()
            .unwrap_or(0)
            .max(prio_header.len())
    } else {
        0
    };
    let until_width = if show_until {
        until_labels
            .iter()
            .map(|(s, _)| s.len())
            .max()
            .unwrap_or(3)
            .max(3)
    } else {
        0
    };
    let desc_width = if show_desc {
        desc_labels
            .iter()
            .map(|s| s.len())
            .max()
            .unwrap_or(0)
            .max("DESC".len())
    } else {
        0
    };
    let assignee_width = if show_assignee {
        assignee_labels
            .iter()
            .map(|s| s.len())
            .max()
            .unwrap_or(0)
            .max("ASSIGNEE".len())
    } else {
        0
    };
    let tags_width = if show_tags {
        tag_labels
            .iter()
            .map(|s| s.len())
            .max()
            .unwrap_or(0)
            .max("TAGS".len())
    } else {
        0
    };

    let term_w = color::terminal_width();
    let fixed = id_width
        + 1
        + if show_prio { prio_width + 1 } else { 0 }
        + if show_until { until_width + 1 } else { 0 }
        + if show_desc { desc_width + 1 } else { 0 }
        + if show_assignee { assignee_width + 1 } else { 0 }
        + if show_tags { tags_width + 1 } else { 0 };

    // Prefer hugging content: TITLE column = max(longest title, "TITLE")
    // + 5 right-margin. If that does not fit in the terminal, fall back
    // to Joy-style truncation and let the table span the full width.
    let longest_title = rows
        .iter()
        .map(|r| match r {
            LsRow::Task(t) => display_width(&t.item.title),
            LsRow::Occurrence { title, .. } => display_width(title),
        })
        .max()
        .unwrap_or(0);
    let title_natural = longest_title.max("TITLE".len()) + 5;
    let min_title = 20;
    let (title_col, truncate) = if fixed + title_natural <= term_w {
        (title_natural, false)
    } else {
        (term_w.saturating_sub(fixed).max(min_title), true)
    };
    let frame_w = fixed + title_col;

    // Column order: ID [PRIO] [UNTIL] TITLE [ASSIGNEE] [TAGS]. Tags sit
    // rightmost; assignee is the column immediately to the left of tags.
    let mut headers: Vec<(&str, usize)> = vec![("ID", id_width)];
    if show_prio {
        headers.push((prio_header, prio_width));
    }
    if show_until {
        headers.push(("UNTIL", until_width));
    }
    headers.push(("TITLE", title_col));
    if show_desc {
        headers.push(("DESC", desc_width));
    }
    if show_assignee {
        headers.push(("ASSIGNEE", assignee_width));
    }
    if show_tags {
        headers.push(("TAGS", tags_width));
    }
    println!("{}", color::header(&headers, frame_w));

    for (i, row) in rows.iter().enumerate() {
        let label = &labels[i];
        let prio_str = prio_labels[i];
        let (until_str, until_sev) = &until_labels[i];
        let desc_str = &desc_labels[i];
        let assignee_str = &assignee_labels[i];
        let tag_str = &tag_labels[i];

        let mut line = color::id(&format!("{label:<id_width$}"));
        if show_prio {
            let cell = match row {
                LsRow::Task(t) if !prio_str.is_empty() => {
                    let colored = colored_priority(&t.item.priority, prio_str);
                    let pad = prio_width.saturating_sub(prio_str.len());
                    format!("{colored}{}", " ".repeat(pad))
                }
                _ => format!("{:<w$}", "", w = prio_width),
            };
            line.push_str(&format!(" {cell}"));
        }
        if show_until {
            let cell = if until_str.is_empty() {
                format!("{:<w$}", "", w = until_width)
            } else {
                let padded = format!("{until_str:<until_width$}");
                match until_sev {
                    Some(sev) => colored_until(&padded, *sev),
                    None => color::inactive(&padded),
                }
            };
            line.push_str(&format!(" {cell}"));
        }
        // Strikethrough + dim for closed, fainter for archived. The
        // styling wraps only the title text; trailing column padding
        // stays plain so the line isn't struck through across empty
        // space. In truncated mode we reserve 2 right-margin chars so
        // the `...` ending doesn't touch the next column.
        let full_title = match row {
            LsRow::Task(t) => t.item.title.as_str(),
            LsRow::Occurrence { title, .. } => title.as_str(),
        };
        let title_text = if truncate {
            truncate_title(full_title, title_col.saturating_sub(2))
        } else {
            full_title.to_string()
        };
        let styled = match row {
            LsRow::Task(t) if t.archived => color::strikethrough_faint(&title_text),
            LsRow::Task(t) if matches!(t.item.status, joy_core::model::item::Status::Closed) => {
                color::strikethrough_dim(&title_text)
            }
            LsRow::Task(_) => title_text.clone(),
            // History rows read as completed work: same strike + dim as
            // closed tasks.
            LsRow::Occurrence { .. } => color::strikethrough_dim(&title_text),
        };
        let pad = title_col.saturating_sub(display_width(&title_text));
        line.push_str(&format!(" {styled}{}", " ".repeat(pad)));
        if show_desc {
            // Right-align the count so the digits line up cleanly.
            let cell = if desc_str.is_empty() {
                format!("{:<w$}", "", w = desc_width)
            } else {
                let padded = format!("{desc_str:>desc_width$}");
                color::inactive(&padded)
            };
            line.push_str(&format!(" {cell}"));
        }
        if show_assignee {
            let cell = format!("{assignee_str:<assignee_width$}");
            line.push_str(&format!(" {cell}"));
        }
        if show_tags {
            let cell = format!("{tag_str:<tags_width$}");
            line.push_str(&format!(" {}", color::info(&cell)));
        }
        // Trim trailing whitespace so the row doesn't paint past the
        // visible content in color mode.
        println!("{}", line.trim_end());
    }

    // Footer: task count plus the resolved data location, so the active
    // store is always visible (especially when the list is empty because
    // you are in the wrong directory). Path dimmed, home abbreviated.
    println!("{}", color::separator(frame_w));
    let task_count = rows.len() - occ_count;
    let counts = if occ_count == 0 {
        color::plural(task_count, "task")
    } else if task_count == 0 {
        color::plural(occ_count, "occurrence")
    } else {
        format!(
            "{}, {}",
            color::plural(task_count, "task"),
            color::plural(occ_count, "occurrence")
        )
    };
    println!(
        "{}  {}",
        color::label(&counts),
        color::inactive(&abbreviate_home(&storage::jyn_dir(root)))
    );
    Ok(())
}

/// Collect completed-occurrence rows (`#N@DATE`, done date, title) from
/// recurring tasks for the --closed / --all views, most recent first.
/// These are read-only history rows synthesised from each series'
/// override list; the bare `#N` always addresses the live series.
fn collect_occurrences(tasks: &[Task], args: &LsArgs) -> Vec<(String, When, String)> {
    let mut rows: Vec<(String, When, String)> = Vec::new();
    for t in tasks {
        if t.archived && !args.all {
            continue;
        }
        if !args
            .tags
            .iter()
            .all(|want| t.item.tags.iter().any(|h| h == want))
        {
            continue;
        }
        let short = display::short_id(&t.item.id);
        for o in &t.completed_occurrences {
            rows.push((
                format!("{short}@{}", o.occurrence),
                o.occurrence,
                t.item.title.clone(),
            ));
        }
    }
    // Most recent first: compare by instant, a day as the end of the local
    // day like any `until`, so date-only and time-bearing occurrences order
    // consistently.
    rows.sort_by_key(|row| std::cmp::Reverse(row.1.instant(Role::Until)));
    rows
}

/// Abbreviate a leading home-directory prefix to `~` for display.
/// Falls back to the unmodified path when HOME is unset or unrelated.
fn abbreviate_home(path: &Path) -> String {
    let s = path.display().to_string();
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            if let Some(rest) = s.strip_prefix(&home) {
                return format!("~{rest}");
            }
        }
    }
    s
}

fn run_show(root: &Path, id: &str, mode: LabelMode) -> Result<()> {
    let task = storage::load_task(root, id).context("loading task")?;
    let short = display::short_id(&task.item.id);
    let today = Local::now().date_naive();
    let width = color::terminal_width();

    // ---- Top band: identity + classification ----
    // Plain-text chunks power the width math; colored chunks power the
    // print. They must stay in sync.
    let mut left_plain: Vec<String> = vec![format!("{}  {}", short, task.item.id)];
    let mut left_colored: Vec<String> = vec![format!(
        "{}  {}",
        color::id(&short),
        color::label(&task.item.id)
    )];

    if !task.item.assignees.is_empty() {
        let members = task
            .item
            .assignees
            .iter()
            .map(|a| a.member.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        left_plain.push(format!("Assignee: {members}"));
        left_colored.push(format!("{} {members}", color::label("Assignee:")));
    }
    if let Some(p_label) = priority_label(&task.item.priority, mode) {
        left_plain.push(format!("Prio: {p_label}"));
        left_colored.push(format!(
            "{} {}",
            color::label("Prio:"),
            colored_priority(&task.item.priority, p_label)
        ));
    }
    if let Some(src) = &task.source {
        left_plain.push(format!("Source: {src}"));
        left_colored.push(format!("{} {src}", color::label("Source:")));
    }
    if let Some(rule) = &task.recurrence {
        left_plain.push(format!("Recurs: {rule}"));
        left_colored.push(format!("{} {rule}", color::label("Recurs:")));
    }

    let (right_plain, right_colored) = if task.item.tags.is_empty() {
        (String::new(), String::new())
    } else {
        let joined = task.item.tags.join(" ");
        (
            format!("Tags: {joined}"),
            format!("{} {}", color::label("Tags:"), color::info(&joined)),
        )
    };

    let left_joined_plain = left_plain.join(", ");
    let left_joined_colored = left_colored.join(&color::label(", "));

    println!("{}", color::separator(width));
    if right_plain.is_empty() {
        println!("{left_joined_colored}");
    } else {
        let pad = width
            .saturating_sub(left_joined_plain.len() + right_plain.len())
            .max(1);
        println!(
            "{}{}{}",
            left_joined_colored,
            " ".repeat(pad),
            right_colored
        );
    }

    // ---- Middle band: the actual content ----
    println!("{}", color::separator(width));
    let label_w = "Description:".len();
    println!(
        "{:<w$} {}",
        color::label("Title:"),
        task.item.title,
        w = label_w
    );
    if let Some(d) = task.item.until {
        let (label, sev) = when::render_when(until_day(d), today, mode);
        // A moment is shown in local time with its time of day; a day is
        // shown as the day alone.
        let shown = d.label();
        let label_with_time = match shown.split_once(' ') {
            Some((_, time)) => format!("{label} {time}"),
            None => label,
        };
        let value = if label_with_time == shown {
            colored_until(&label_with_time, sev)
        } else {
            format!(
                "{} ({})",
                colored_until(&label_with_time, sev),
                color::label(&shown)
            )
        };
        println!("{:<w$} {value}", color::label("Until:"), w = label_w);
    }
    if let Some(desc) = &task.item.description {
        if !desc.is_empty() {
            let indent = " ".repeat(label_w + 1);
            let wrap_w = width.saturating_sub(label_w + 1).max(20);
            let mut first_line_label_printed = false;
            for para in desc.lines() {
                let wrapped = wrap_text(para, wrap_w);
                let mut wrapped_iter = wrapped.into_iter();
                if let Some(first) = wrapped_iter.next() {
                    if !first_line_label_printed {
                        println!("{:<w$} {first}", color::label("Description:"), w = label_w);
                        first_line_label_printed = true;
                    } else {
                        println!("{indent}{first}");
                    }
                }
                for rest in wrapped_iter {
                    println!("{indent}{rest}");
                }
            }
            // Handle the rare case of a fully empty paragraph array
            if !first_line_label_printed {
                println!("{:<w$}", color::label("Description:"), w = label_w);
            }
        }
    }

    // ---- Completed occurrences (recurring series history) ----
    if !task.completed_occurrences.is_empty() {
        println!("{}", color::separator(width));
        println!("{}", color::label("Completed occurrences:"));
        let mut occ: Vec<_> = task.completed_occurrences.iter().collect();
        occ.sort_by(|a, b| {
            b.occurrence
                .instant(Role::Until)
                .cmp(&a.occurrence.instant(Role::Until))
        });
        for o in occ {
            println!(
                "  {}   {}",
                o.occurrence,
                color::inactive(&format!("done {}", o.completed_at.format("%Y-%m-%d %H:%M"))),
            );
        }
    }

    // ---- Bottom band: record timestamps ----
    println!("{}", color::separator(width));
    // Whole footer line in label color - timestamps are record
    // metadata, not content, and should recede visually.
    let mut footer_parts = vec![
        format!("Created: {}", task.item.created.format("%Y-%m-%d %H:%M")),
        format!("Updated: {}", task.item.updated.format("%Y-%m-%d %H:%M")),
    ];
    if let Some(ts) = task.closed_at {
        footer_parts.push(format!("Closed: {}", ts.format("%Y-%m-%d %H:%M")));
    }
    if let Some(ts) = task.archived_at {
        footer_parts.push(format!("Archived: {}", ts.format("%Y-%m-%d %H:%M")));
    }
    println!("{}", color::label(&footer_parts.join(", ")));
    println!("{}", color::separator(width));
    Ok(())
}

fn run_edit(root: &Path, args: EditArgs, mode: LabelMode) -> Result<()> {
    let mut task = storage::load_task(root, &args.id).context("loading task")?;
    let today = Local::now().date_naive();

    if let Some(t) = args.title {
        if t.trim().is_empty() {
            anyhow::bail!("title must not be empty");
        }
        task.item.title = t;
    }
    if args.no_until {
        task.item.until = None;
    }
    if let Some(s) = args.until.as_deref() {
        task.item.until = Some(read_until(s, today)?);
    }
    if let Some(p) = args.priority {
        task.item.priority = p.into_core();
    }
    for tag in &args.add_tags {
        if !task.item.tags.iter().any(|t| t == tag) {
            task.item.tags.push(tag.clone());
        }
    }
    if !args.remove_tags.is_empty() {
        task.item.tags.retain(|t| !args.remove_tags.contains(t));
    }
    if args.no_description {
        task.item.description = None;
    }
    if let Some(desc) = args.description {
        task.item.description = Some(desc);
    }
    for member in &args.assign {
        if !task
            .item
            .assignees
            .iter()
            .any(|a| a.member == member.as_str())
        {
            task.item.assignees.push(joy_core::model::item::Assignee {
                member: member.clone().into(),
                capabilities: Vec::new(),
            });
        }
    }
    if !args.unassign.is_empty() {
        task.item
            .assignees
            .retain(|a| !args.unassign.iter().any(|m| a.member == m.as_str()));
    }
    if args.no_recur {
        task.recurrence = None;
    }
    if let Some(input) = args.recur.as_deref() {
        let rrule = jyn_core::recurrence::parse_input(input).map_err(anyhow::Error::msg)?;
        task.recurrence = Some(rrule);
    }

    task.item.updated = chrono::Utc::now();
    storage::update_task(root, &task).context("saving task")?;

    let all = storage::load_tasks(root).unwrap_or_default();
    let full_ids: Vec<&str> = all.iter().map(|t| t.item.id.as_str()).collect();
    let labels = display::format_ids(&full_ids);
    let label = all
        .iter()
        .zip(labels.iter())
        .find_map(|(t, l)| (t.item.id == task.item.id).then_some(l.as_str()))
        .unwrap_or("");
    let mut line = format!(
        "{} {}  {}",
        color::success("updated"),
        color::id(label),
        task.item.title
    );
    if let Some(p_label) = priority_label(&task.item.priority, mode) {
        line.push_str(&format!(
            "  {}",
            colored_priority(&task.item.priority, p_label)
        ));
    }
    if let Some(d) = task.item.until {
        let (lbl, sev) = when::render_when(until_day(d), today, mode);
        line.push_str(&format!("  {}", colored_until(&lbl, sev)));
    }
    if !task.item.tags.is_empty() {
        line.push_str(&format!("  {}", render_tags(&task.item.tags)));
    }
    println!("{line}");
    Ok(())
}

fn run_close(root: &Path, id: &str) -> Result<()> {
    let mut task = storage::load_task(root, id).context("loading task")?;
    let short = display::short_id(&task.item.id);
    if matches!(task.item.status, joy_core::model::item::Status::Closed) {
        anyhow::bail!("{short} is already closed");
    }
    let now = chrono::Utc::now();

    // Recurring tasks complete the current occurrence and advance (or close
    // the series when the rule is exhausted). See JOT-000A / JYN-000A-B1.
    match task.complete_occurrence(now)? {
        jyn_core::model::CompletionResult::Advanced { next } => {
            task.item.updated = now;
            storage::update_task(root, &task).context("saving task")?;
            println!(
                "{} {}  {}  {}",
                color::success("done"),
                color::id(&short),
                task.item.title,
                color::inactive(&format!("next {next}")),
            );
        }
        jyn_core::model::CompletionResult::Ended => {
            task.item.updated = now;
            storage::update_task(root, &task).context("saving task")?;
            println!(
                "{} {}  {}  {}",
                color::success("closed"),
                color::id(&short),
                task.item.title,
                color::inactive("recurrence complete"),
            );
        }
        jyn_core::model::CompletionResult::NotRecurring => {
            task.item.status = joy_core::model::item::Status::Closed;
            task.closed_at = Some(now);
            task.item.updated = now;
            storage::update_task(root, &task).context("saving task")?;
            println!(
                "{} {}  {}",
                color::success("closed"),
                color::id(&short),
                task.item.title
            );
        }
    }
    Ok(())
}

/// Parse the occurrence part of `SERIES@...`. The datetime form is read as
/// UTC, because the address that `jyn ls --closed` prints is written in UTC.
fn parse_occurrence(id: &str, occ_str: &str) -> Result<When> {
    if occ_str.contains('T') {
        let ndt = chrono::NaiveDateTime::parse_from_str(occ_str, "%Y-%m-%dT%H:%M")
            .or_else(|_| chrono::NaiveDateTime::parse_from_str(occ_str, "%Y-%m-%dT%H:%M:%S"))
            .map_err(|_| {
                anyhow::anyhow!(
                    "invalid occurrence datetime in '{id}': expected SERIES@YYYY-MM-DDTHH:MM"
                )
            })?;
        Ok(When::DateTime(ndt.and_utc()))
    } else {
        let d = chrono::NaiveDate::parse_from_str(occ_str, "%Y-%m-%d").map_err(|_| {
            anyhow::anyhow!("invalid occurrence in '{id}': expected SERIES@YYYY-MM-DD")
        })?;
        Ok(When::Date(d))
    }
}

fn run_reopen(root: &Path, id: &str) -> Result<()> {
    // Occurrence form `SERIES@YYYY-MM-DD` or `SERIES@YYYY-MM-DDTHH:MM`:
    // reopen one completed occurrence of a recurring series rather than
    // the series itself. See JOT-000A / JYN-000C-B5.
    if let Some((series, occ_str)) = id.split_once('@') {
        let occ = parse_occurrence(id, occ_str)?;
        let mut task = storage::load_task(root, series).context("loading task")?;
        let now = chrono::Utc::now();
        if !task.reopen_occurrence(occ, now) {
            let short = display::short_id(&task.item.id);
            anyhow::bail!("no completed occurrence {occ_str} on {short}");
        }
        storage::update_task(root, &task).context("saving task")?;
        let short = display::short_id(&task.item.id);
        println!(
            "{} {}@{}  {}",
            color::success("reopened"),
            color::id(&short),
            occ_str,
            task.item.title
        );
        return Ok(());
    }

    let mut task = storage::load_task(root, id).context("loading task")?;
    task.item.status = joy_core::model::item::Status::New;
    task.closed_at = None;
    task.item.updated = chrono::Utc::now();
    storage::update_task(root, &task).context("saving task")?;
    let short = display::short_id(&task.item.id);
    println!(
        "{} {}  {}",
        color::success("reopened"),
        color::id(&short),
        task.item.title
    );
    Ok(())
}

fn run_archive(root: &Path, id: &str) -> Result<()> {
    let mut task = storage::load_task(root, id).context("loading task")?;
    let now = chrono::Utc::now();
    task.archived = true;
    task.archived_at = Some(now);
    task.item.updated = now;
    storage::update_task(root, &task).context("saving task")?;
    let short = display::short_id(&task.item.id);
    println!(
        "{} {}  {}",
        color::success("archived"),
        color::id(&short),
        task.item.title
    );
    Ok(())
}

fn run_unarchive(root: &Path, id: &str) -> Result<()> {
    let mut task = storage::load_task(root, id).context("loading task")?;
    task.archived = false;
    task.archived_at = None;
    task.item.updated = chrono::Utc::now();
    storage::update_task(root, &task).context("saving task")?;
    let short = display::short_id(&task.item.id);
    println!(
        "{} {}  {}",
        color::success("unarchived"),
        color::id(&short),
        task.item.title
    );
    Ok(())
}

fn run_assign(root: &Path, id: &str, member: &str) -> Result<()> {
    let mut task = storage::load_task(root, id).context("loading task")?;
    if !task.item.assignees.iter().any(|a| a.member == member) {
        task.item.assignees.push(joy_core::model::item::Assignee {
            member: member.to_string().into(),
            capabilities: Vec::new(),
        });
    }
    task.item.updated = chrono::Utc::now();
    storage::update_task(root, &task).context("saving task")?;
    let short = display::short_id(&task.item.id);
    println!(
        "{} {} to {}",
        color::success("assigned"),
        color::id(&short),
        member
    );
    Ok(())
}

fn run_rm(root: &Path, id: &str) -> Result<()> {
    let task = storage::delete_task(root, id).context("deleting task")?;
    let remaining = storage::load_tasks(root).unwrap_or_default();
    let mut all_ids: Vec<&str> = remaining.iter().map(|t| t.item.id.as_str()).collect();
    all_ids.push(task.item.id.as_str());
    let labels = display::format_ids(&all_ids);
    let label = labels.last().map(String::as_str).unwrap_or("");
    println!(
        "{} {}  {}",
        color::success("removed"),
        color::id(label),
        task.item.title
    );
    Ok(())
}

/// Color until labels on a traffic-light-plus-dim gradient so dates are
/// always visually distinct from the title: overdue red, today yellow,
/// soon (this week) secondary green, later dim grey.
/// Apply the user-selected sort mode to `tasks`. All modes keep
/// archived/closed at the bottom (archived last, closed after active)
/// so the secondary dimension only reorders within those buckets.
fn apply_sort(tasks: &mut [&Task], mode: SortMode, reverse: bool, today: chrono::NaiveDate) {
    match mode {
        SortMode::Smart => tasks.sort_by_key(|t| sort_key(t, today)),
        SortMode::Created => tasks.sort_by_key(|t| (t.archived, is_closed(t), t.item.created)),
        SortMode::Updated => {
            // Updated: newest first (reverse the created-style tuple).
            tasks.sort_by(|a, b| {
                (a.archived, is_closed(a), std::cmp::Reverse(a.item.updated)).cmp(&(
                    b.archived,
                    is_closed(b),
                    std::cmp::Reverse(b.item.updated),
                ))
            });
        }
        SortMode::Priority => {
            tasks.sort_by_key(|t| {
                (
                    t.archived,
                    is_closed(t),
                    priority_rank(&t.item.priority),
                    t.item.created,
                )
            });
        }
        SortMode::Until => {
            // No-date tasks always land at the end within their bucket.
            // Compare on the UTC instant so date and datetime variants
            // order consistently.
            tasks.sort_by_key(|t| {
                (
                    t.archived,
                    is_closed(t),
                    t.item.until.is_none(),
                    t.item.until.map(|d| d.instant(Role::Until)),
                    t.item.created,
                )
            });
        }
        SortMode::Title => {
            tasks.sort_by(|a, b| {
                (a.archived, is_closed(a), a.item.title.to_lowercase()).cmp(&(
                    b.archived,
                    is_closed(b),
                    b.item.title.to_lowercase(),
                ))
            });
        }
    }
    if reverse {
        tasks.reverse();
    }
}

fn is_closed(t: &Task) -> bool {
    matches!(t.item.status, joy_core::model::item::Status::Closed)
}

fn priority_rank(p: &joy_core::model::item::Priority) -> u8 {
    use joy_core::model::item::Priority::*;
    match p {
        Extreme => 0,
        Critical => 1,
        High => 2,
        Medium => 3,
        Low => 4,
    }
}

/// Ordering key for the default ls sort.
///
/// The tuple sorts lexicographically; lower values float to the top.
///   0. archived (false < true)       - active + closed before archived
///   1. closed   (false < true)       - active before closed
///   2. urgency  (u8)                 - overdue, today, soon, later, none
///   3. priority (u8)                 - extreme, critical, high, medium, low
///   4. created  (DateTime<Utc>)      - older first as a stable tiebreak
fn sort_key(
    task: &Task,
    today: chrono::NaiveDate,
) -> (bool, bool, u8, u8, chrono::DateTime<chrono::Utc>) {
    let closed = matches!(task.item.status, joy_core::model::item::Status::Closed);
    let urgency: u8 = match task.item.until {
        Some(d) => {
            // Urgency bucket on the calendar date; time-of-day does not
            // change today/overdue semantics.
            let delta = (until_day(d) - today).num_days();
            if delta < 0 {
                0 // overdue
            } else if delta == 0 {
                1 // today
            } else if delta <= 6 {
                2 // soon (this week)
            } else {
                3 // later
            }
        }
        None => 4, // no date
    };
    let priority: u8 = match task.item.priority {
        joy_core::model::item::Priority::Extreme => 0,
        joy_core::model::item::Priority::Critical => 1,
        joy_core::model::item::Priority::High => 2,
        joy_core::model::item::Priority::Medium => 3,
        joy_core::model::item::Priority::Low => 4,
    };
    (task.archived, closed, urgency, priority, task.item.created)
}

fn colored_until(label: &str, severity: Urgency) -> String {
    match severity {
        Urgency::Overdue => color::danger(label),
        Urgency::Today => color::warning(label),
        Urgency::Soon => color::label(label),
        Urgency::Later => color::inactive(label),
    }
}

/// Priority label for display. Returns `None` for the default Medium
/// so callers can hide the column and status cell when nothing is
/// out-of-band. `Long` spells names out ('extreme'), `Short` uses the
/// three-letter abbreviations from joy-cli ('ext').
fn priority_label(p: &Priority, mode: LabelMode) -> Option<&'static str> {
    match (p, mode) {
        (Priority::Low, _) => Some("low"),
        (Priority::Medium, _) => None,
        (Priority::High, LabelMode::Long) => Some("high"),
        (Priority::High, LabelMode::Short) => Some("hig"),
        (Priority::Critical, LabelMode::Long) => Some("critical"),
        (Priority::Critical, LabelMode::Short) => Some("crt"),
        (Priority::Extreme, LabelMode::Long) => Some("extreme"),
        (Priority::Extreme, LabelMode::Short) => Some("ext"),
    }
}

fn colored_priority(p: &Priority, label: &str) -> String {
    match p {
        Priority::Low => color::inactive(label),
        Priority::Medium => label.to_string(),
        Priority::High => color::danger(label),
        Priority::Critical | Priority::Extreme => color::danger_bold(label),
    }
}

/// Word-wrap text to the given width. Whitespace-only input returns empty.
/// Words longer than the width are emitted on their own line uncut (so the
/// terminal decides how to visually break them).
fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if current.is_empty() {
            current.push_str(word);
        } else if current.len() + 1 + word.len() <= width {
            current.push(' ');
            current.push_str(word);
        } else {
            lines.push(std::mem::take(&mut current));
            current.push_str(word);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// Truncate a title to `max_len` characters, appending `...` when the
/// original exceeds the limit. Returns the original string untouched
/// when it already fits.
fn truncate_title(title: &str, max_len: usize) -> String {
    if display_width(title) <= max_len {
        return title.to_string();
    }
    if max_len <= 3 {
        return ".".repeat(max_len);
    }
    // the same cut as joy's `ls`: whole characters up to the width
    let target = max_len - 3;
    let mut width = 0;
    let mut end = 0;
    for c in title.chars() {
        let w = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if width + w > target {
            break;
        }
        width += w;
        end += c.len_utf8();
    }
    format!("{}...", &title[..end])
}

/// Columns a text takes on screen: not its bytes.
fn display_width(text: &str) -> usize {
    unicode_width::UnicodeWidthStr::width(text)
}

fn render_tags(tags: &[String]) -> String {
    tags.iter()
        .map(|t| color::info(&format!("#{t}")))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod until_tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn a_day_typed_as_until_stays_a_day() {
        let today = day(2026, 11, 20);
        let until = read_until("2026-12-01", today).unwrap();
        assert_eq!(until, When::Date(day(2026, 12, 1)));
        assert_eq!(until.label(), "2026-12-01");
        assert_eq!(until_day(until), day(2026, 12, 1));
        // words are days too
        let tomorrow = read_until("tomorrow", today).unwrap();
        assert_eq!(tomorrow, When::Date(day(2026, 11, 21)));
        assert_eq!(until_day(tomorrow), day(2026, 11, 21));
        assert_eq!(
            read_until("-3d", today).unwrap(),
            When::Date(day(2026, 11, 17))
        );
    }

    #[test]
    fn a_time_typed_is_a_moment_and_a_bad_word_is_refused() {
        let today = day(2026, 11, 20);
        let at = read_until("2026-12-01 10:30", today).unwrap();
        assert!(matches!(at, When::DateTime(_)));
        assert_eq!(at.label(), "2026-12-01 10:30");
        assert!(read_until("someday", today).is_err());
    }

    /// JYN-01: the verifier's trace. At 80 columns the cut is at byte 72,
    /// in the middle of the `ä` that takes bytes 71 and 72.
    #[test]
    fn a_title_is_cut_on_a_character_not_inside_one() {
        let title = format!("{}ä{}", "a".repeat(71), "bcdef");
        let cut = truncate_title(&title, 75);
        assert_eq!(cut, format!("{}ä...", "a".repeat(71)));
        assert_eq!(display_width(&cut), 75);
        // an emoji takes two columns and four bytes
        assert_eq!(truncate_title("ab😀😀😀", 6), "ab...");
        // what fits stays as it is
        assert_eq!(truncate_title("Übersicht", 9), "Übersicht");
    }
}

#[cfg(test)]
mod occurrence_tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn datetime_occurrence_is_read_as_utc() {
        let when = parse_occurrence("S@2026-04-13T14:00", "2026-04-13T14:00").unwrap();
        let expected = chrono::Utc.with_ymd_and_hms(2026, 4, 13, 14, 0, 0).unwrap();
        assert_eq!(when, When::DateTime(expected));
    }

    #[test]
    fn date_occurrence_stays_a_date() {
        let when = parse_occurrence("S@2026-04-13", "2026-04-13").unwrap();
        let d = chrono::NaiveDate::from_ymd_opt(2026, 4, 13).unwrap();
        assert_eq!(when, When::Date(d));
    }

    #[test]
    fn bad_occurrence_is_an_error() {
        assert!(parse_occurrence("S@x", "x").is_err());
        assert!(parse_occurrence("S@xTy", "xTy").is_err());
    }
}
