// Copyright (c) 2026 Joydev GmbH (joydev.com)
// SPDX-License-Identifier: MIT

//! Workspace storage for jyn.
//!
//! Jyn reuses joy-core's `store::read_yaml` (tasks go through `read_task`)
//! and ID helpers (`item_filename`, `title_hash_suffix`)
//! to operate on `.jyn/` without duplicating IO logic or requiring changes
//! to joy-core. See `docs/dev/Architecture.md`.

use std::path::{Path, PathBuf};

use joy_core::items::title_hash_suffix;
use joy_core::model::item::item_filename;

use crate::error::JynError;
use crate::model::Task;
use serde_yaml_ng::Value;

pub const JYN_DIR: &str = ".jyn";
pub const ITEMS_DIR: &str = "items";
pub const ACRONYM: &str = "TODO";

pub fn jyn_dir(root: &Path) -> PathBuf {
    root.join(JYN_DIR)
}

/// Walk up from `start` to the nearest directory that contains a `.jyn/`
/// subdirectory, and return that directory (the workspace root). Mirrors
/// how git and joy locate their data dir, so running jyn from a
/// subdirectory still finds the workspace above it. Returns `None` when
/// no `.jyn/` exists between `start` and the filesystem root; callers
/// then fall back to `start` so a first `jyn add` creates `.jyn/` there.
pub fn find_workspace_root(start: &Path) -> Option<PathBuf> {
    let mut dir = Some(start);
    while let Some(d) = dir {
        if d.join(JYN_DIR).is_dir() {
            return Some(d.to_path_buf());
        }
        dir = d.parent();
    }
    None
}

pub fn items_dir(root: &Path) -> PathBuf {
    jyn_dir(root).join(ITEMS_DIR)
}

/// Create `.jyn/items/` if missing. Idempotent.
pub fn ensure_items_dir(root: &Path) -> Result<(), JynError> {
    let dir = items_dir(root);
    std::fs::create_dir_all(&dir)
        .map_err(|e| JynError::Other(format!("cannot create {}: {}", dir.display(), e)))
}

/// A task file from before the due date became the item's `until`
/// (JOY-02E9-C5) says `due`, or the older `due_date`. It reads as `until`
/// here, and says `until` when the task is next saved. A file that says
/// both keeps its `until`. This is the only place that knows the old
/// words; the job of the migration is the same as joy's item migrations.
pub fn migrate_due(mut value: Value) -> Value {
    if let Some(map) = value.as_mapping_mut() {
        for old in ["due", "due_date"] {
            if let Some(date) = map.remove(old) {
                if !map.contains_key("until") {
                    map.insert("until".into(), date);
                }
            }
        }
    }
    value
}

/// Read one task file, old words included ([`migrate_due`]).
pub fn read_task(path: &Path) -> Result<Task, JynError> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| JynError::Other(format!("cannot read {}: {}", path.display(), e)))?;
    let value: Value = serde_yaml_ng::from_str(&text)
        .map_err(|e| JynError::Other(format!("{}: {}", path.display(), e)))?;
    serde_yaml_ng::from_value(migrate_due(value))
        .map_err(|e| JynError::Other(format!("{}: {}", path.display(), e)))
}

/// Write a task to `.jyn/items/{ID}-{slug}.yaml`.
pub fn save_task(root: &Path, task: &Task) -> Result<(), JynError> {
    ensure_items_dir(root)?;
    let filename = item_filename(&task.item.id, &task.item.title);
    let path = items_dir(root).join(filename);
    write_yaml_atomic(&path, task)
}

/// Serialize to a temp file next to the target and rename it over the
/// target, so a crash never leaves a truncated task file behind.
fn write_yaml_atomic(path: &Path, task: &Task) -> Result<(), JynError> {
    let yaml = serde_yaml_ng::to_string(task)
        .map_err(|e| JynError::Other(format!("cannot serialize task: {e}")))?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = path.with_file_name(format!(".{name}.tmp"));
    if let Err(e) = std::fs::write(&tmp, yaml).and_then(|()| std::fs::rename(&tmp, path)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(JynError::Other(format!(
            "cannot write {}: {}",
            path.display(),
            e
        )));
    }
    Ok(())
}

/// Load all tasks from `.jyn/items/`, sorted by filename.
pub fn load_tasks(root: &Path) -> Result<Vec<Task>, JynError> {
    let dir = items_dir(root);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut entries: Vec<_> = std::fs::read_dir(&dir)
        .map_err(|e| JynError::Other(format!("cannot read {}: {}", dir.display(), e)))?
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.path()
                .extension()
                .is_some_and(|ext| ext == "yaml" || ext == "yml")
        })
        .collect();
    entries.sort_by_key(|e| e.file_name());

    let mut tasks = Vec::with_capacity(entries.len());
    for entry in entries {
        tasks.push(read_task(&entry.path())?);
    }
    Ok(tasks)
}

/// Find the file for a task ID. Accepts the display short form (`#A1`,
/// `A1`), the ADR-027 short form (`TODO-00A1`), or the full form
/// (`TODO-00A1-EA`). Returns an error if the ID is ambiguous or missing.
pub fn find_task_file(root: &Path, id: &str) -> Result<PathBuf, JynError> {
    let dir = items_dir(root);
    if !dir.is_dir() {
        return Err(JynError::Other(format!("task not found: {id}")));
    }
    let normalized = crate::display::normalize_id_input(id);
    let prefix = format!("{normalized}-");

    let matches: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map_err(|e| JynError::Other(format!("cannot read {}: {}", dir.display(), e)))?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().to_uppercase().starts_with(&prefix))
                .unwrap_or(false)
        })
        .collect();

    match matches.len() {
        0 => Err(JynError::Other(format!("task not found: {id}"))),
        1 => Ok(matches.into_iter().next().unwrap()),
        _ => Err(JynError::Other(format!(
            "ambiguous ID {id}: {} matches",
            matches.len()
        ))),
    }
}

/// Load a single task by its full or short ID.
pub fn load_task(root: &Path, id: &str) -> Result<Task, JynError> {
    let path = find_task_file(root, id)?;
    read_task(&path)
}

/// Overwrite a task on disk. If the title changed and produced a new
/// filename (slug-derived), the old file is removed.
pub fn update_task(root: &Path, task: &Task) -> Result<(), JynError> {
    let old_path = find_task_file(root, &task.item.id)?;
    save_task(root, task)?;
    let new_path = items_dir(root).join(item_filename(&task.item.id, &task.item.title));
    if old_path != new_path {
        let _ = std::fs::remove_file(&old_path);
    }
    Ok(())
}

/// Delete a task by ID. Returns the deleted task.
pub fn delete_task(root: &Path, id: &str) -> Result<Task, JynError> {
    let path = find_task_file(root, id)?;
    let task: Task = read_task(&path)?;
    std::fs::remove_file(&path)
        .map_err(|e| JynError::Other(format!("cannot remove {}: {}", path.display(), e)))?;
    Ok(task)
}

/// Generate the next ID in the form `TODO-XXXX-YY` (ADR-027).
pub fn next_id(root: &Path, title: &str) -> Result<String, JynError> {
    let suffix = title_hash_suffix(title);
    let dir = items_dir(root);
    if !dir.is_dir() {
        return Ok(format!("{ACRONYM}-0001-{suffix}"));
    }

    let prefix = format!("{ACRONYM}-");
    let mut max_num: u16 = 0;
    for entry in std::fs::read_dir(&dir)
        .map_err(|e| JynError::Other(format!("cannot read {}: {}", dir.display(), e)))?
        .filter_map(|e| e.ok())
    {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if let Some(rest) = name.strip_prefix(&prefix) {
            if let Some(hex) = rest.get(..4) {
                if let Ok(n) = u16::from_str_radix(hex, 16) {
                    max_num = max_num.max(n);
                }
            }
        }
    }

    let next = max_num.checked_add(1).ok_or_else(|| {
        JynError::Other(format!("{ACRONYM} ID space exhausted (max {ACRONYM}-FFFF)"))
    })?;
    Ok(format!("{ACRONYM}-{next:04X}-{suffix}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn make_task(id: &str, title: &str) -> Task {
        Task::new(id.into(), title.into())
    }

    /// The file of a task from before `until`, by the word it used.
    fn old_file(dir: &Path, key: &str, date: &str) {
        ensure_items_dir(dir).unwrap();
        let text = format!(
            "id: TODO-0001-AA\ntitle: Old\ntype: task\nstatus: new\npriority: medium\n{key}: {date}\ncreated: 2026-04-01T00:00:00Z\nupdated: 2026-04-01T00:00:00Z\n"
        );
        std::fs::write(items_dir(dir).join("TODO-0001-AA-old.yaml"), text).unwrap();
    }

    #[test]
    fn a_task_file_that_says_due_reads_as_until_and_says_until_when_saved() {
        use joy_core::when::When;
        for key in ["due", "due_date"] {
            let dir = tempdir().unwrap();
            old_file(dir.path(), key, "2026-06-01");
            let task = load_task(dir.path(), "TODO-0001-AA").unwrap();
            let day = chrono::NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
            assert_eq!(task.item.until, Some(When::Date(day)), "{key}");
            update_task(dir.path(), &task).unwrap();
            let text = std::fs::read_to_string(items_dir(dir.path()).join("TODO-0001-AA-old.yaml"))
                .unwrap();
            assert!(text.contains("until: 2026-06-01"), "{text}");
            assert!(!text.contains("due"), "{text}");
        }
    }

    #[test]
    fn a_task_file_that_says_both_keeps_its_until() {
        use joy_core::when::When;
        let dir = tempdir().unwrap();
        old_file(dir.path(), "due", "2026-06-01\nuntil: 2026-07-01");
        let task = load_task(dir.path(), "TODO-0001-AA").unwrap();
        let day = chrono::NaiveDate::from_ymd_opt(2026, 7, 1).unwrap();
        assert_eq!(task.item.until, Some(When::Date(day)));
        assert_eq!(load_tasks(dir.path()).unwrap().len(), 1);
    }

    #[test]
    fn a_task_without_a_due_date_stays_without() {
        let dir = tempdir().unwrap();
        save_task(dir.path(), &make_task("TODO-0001-AB", "Plain")).unwrap();
        let task = load_task(dir.path(), "TODO-0001-AB").unwrap();
        assert!(task.item.until.is_none() && task.item.from.is_none());
    }

    #[test]
    fn save_task_leaves_no_temp_file() {
        let dir = tempdir().unwrap();
        save_task(dir.path(), &make_task("TODO-0001-AA", "Plain")).unwrap();
        save_task(dir.path(), &make_task("TODO-0001-AA", "Plain")).unwrap();
        let names: Vec<String> = std::fs::read_dir(items_dir(dir.path()))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names.len(), 1, "{names:?}");
        assert!(names.iter().all(|n| !n.ends_with(".tmp")), "{names:?}");
        assert_eq!(
            load_task(dir.path(), "TODO-0001-AA").unwrap().item.title,
            "Plain"
        );
    }

    #[test]
    fn update_task_with_a_new_title_leaves_one_file() {
        let dir = tempdir().unwrap();
        let mut task = make_task("TODO-0001-AA", "Old title");
        save_task(dir.path(), &task).unwrap();
        task.item.title = "New title".into();
        update_task(dir.path(), &task).unwrap();
        let count = std::fs::read_dir(items_dir(dir.path())).unwrap().count();
        assert_eq!(count, 1);
        assert_eq!(
            load_task(dir.path(), "TODO-0001-AA").unwrap().item.title,
            "New title"
        );
    }

    #[test]
    fn next_id_first_in_empty_dir() {
        let dir = tempdir().unwrap();
        let id = next_id(dir.path(), "Buy milk").unwrap();
        assert!(id.starts_with("TODO-0001-"), "got: {id}");
        assert_eq!(id.len(), 12);
    }

    #[test]
    fn next_id_increments_after_save() {
        let dir = tempdir().unwrap();
        let t1 = make_task("TODO-0001-A3", "First");
        save_task(dir.path(), &t1).unwrap();
        let id2 = next_id(dir.path(), "Second").unwrap();
        assert!(id2.starts_with("TODO-0002-"), "got: {id2}");
    }

    #[test]
    fn save_then_load_roundtrip() {
        let dir = tempdir().unwrap();
        let id = next_id(dir.path(), "Buy milk").unwrap();
        let task = make_task(&id, "Buy milk");
        save_task(dir.path(), &task).unwrap();
        let loaded = load_tasks(dir.path()).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].item.id, id);
        assert_eq!(loaded[0].item.title, "Buy milk");
    }

    #[test]
    fn load_tasks_empty_returns_empty() {
        let dir = tempdir().unwrap();
        let loaded = load_tasks(dir.path()).unwrap();
        assert!(loaded.is_empty());
    }

    #[test]
    fn delete_removes_file() {
        let dir = tempdir().unwrap();
        let id = next_id(dir.path(), "Temp").unwrap();
        let task = make_task(&id, "Temp");
        save_task(dir.path(), &task).unwrap();
        let deleted = delete_task(dir.path(), &id).unwrap();
        assert_eq!(deleted.item.id, id);
        assert!(load_tasks(dir.path()).unwrap().is_empty());
    }

    #[test]
    fn find_task_file_short_form() {
        let dir = tempdir().unwrap();
        let id = next_id(dir.path(), "Short form").unwrap();
        let task = make_task(&id, "Short form");
        save_task(dir.path(), &task).unwrap();
        let short = &id[..9]; // "TODO-0001"
        let path = find_task_file(dir.path(), short).unwrap();
        assert!(path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with(short));
    }

    #[test]
    fn find_workspace_root_walks_up() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join(JYN_DIR)).unwrap();
        let nested = root.join("a").join("b");
        std::fs::create_dir_all(&nested).unwrap();

        // From a nested subdirectory, resolution finds the .jyn/ above.
        let found = find_workspace_root(&nested).unwrap();
        // tempfile may hand back a symlinked path (e.g. /var -> /private/var
        // on macOS), so compare canonical forms rather than the raw paths.
        assert_eq!(found.canonicalize().unwrap(), root.canonicalize().unwrap());
    }

    #[test]
    fn find_workspace_root_none_when_absent() {
        let dir = tempdir().unwrap();
        // No .jyn/ anywhere under this fresh temp dir.
        assert!(find_workspace_root(dir.path()).is_none());
    }

    #[test]
    fn find_task_file_missing_errors() {
        let dir = tempdir().unwrap();
        ensure_items_dir(dir.path()).unwrap();
        let err = find_task_file(dir.path(), "TODO-9999");
        assert!(err.is_err());
    }
}
