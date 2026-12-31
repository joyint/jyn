// Copyright (c) 2026 Joydev GmbH (joydev.com)
// SPDX-License-Identifier: MIT

use chrono::{DateTime, Utc};
use joy_core::when::{Role, When};
use serde::{Deserialize, Serialize};

/// A completed (or otherwise overridden) occurrence of a recurring task,
/// mapping to an iCalendar RECURRENCE-ID override on the series. `comments` is
/// reserved for per-occurrence comments.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompletedOccurrence {
    /// The occurrence's original due value (its RECURRENCE-ID): either a
    /// date (date-only series) or a UTC datetime (time-bearing series).
    pub occurrence: When,
    pub completed_at: DateTime<Utc>,
    /// Per-occurrence comments. Reserved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<joy_core::model::item::Comment>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompletionResult {
    /// Not a recurring series with a due anchor; the caller should do a plain
    /// close instead.
    NotRecurring,
    Advanced {
        next: When,
    },
    /// The recurrence is exhausted; the task is closed for good.
    Ended,
}

/// A Jot task: joy-core::Item plus recurrence and task-specific fields. Serde
/// flatten inherits all base Item fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Task {
    #[serde(flatten)]
    pub item: joy_core::model::item::Item,

    // The task's due date is the item's `until`, a calendar date or an instant:
    // `joy_core::when::When`. Files that say `due` or `due_date` are read as
    // `until`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reminder: Option<DateTime<Utc>>,

    /// Recurrence rule (RFC 5545 RRULE format)
    /// e.g. "FREQ=WEEKLY;BYDAY=MO,WE,FR" or "FREQ=DAILY;INTERVAL=2"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recurrence: Option<String>,

    /// IANA timezone anchoring a time-bearing recurrence (e.g. `Europe/Berlin`),
    /// mapping to iCalendar `DTSTART;TZID=...` so a local wall-clock time
    /// stays stable across DST. Omitted for date-only or UTC recurrences.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recurrence_tz: Option<String>,

    /// First occurrence of the series (its `DTSTART`), set lazily on the first
    /// completion. The rule's anchor, so `COUNT`/`UNTIL` bounds count
    /// occurrences from the start and not from the moving `due`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recurrence_anchor: Option<When>,

    /// Completed occurrences of a recurring series (RECURRENCE-ID
    /// overrides). Empty for non-recurring tasks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub completed_occurrences: Vec<CompletedOccurrence>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,

    /// Source reference for dispatched tasks (e.g. "joy:acme/product:CB-002A")
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,

    /// Timestamp the task was closed. Mirrors VTODO's `COMPLETED` and MS
    /// Graph's `completedDateTime`. Written by `jyn close`, cleared by `jyn
    /// reopen`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<DateTime<Utc>>,

    /// Whether the task has been archived. Git-only concept, never propagated
    /// to CalDAV or MS Graph.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,

    /// Timestamp the task was archived. Written by `jyn archive`, cleared by
    /// `jyn unarchive`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived_at: Option<DateTime<Utc>>,
}

impl Task {
    pub fn new(id: String, title: String) -> Self {
        Self {
            item: joy_core::model::item::Item::new(
                id,
                title,
                joy_core::model::item::ItemType::Task,
                joy_core::model::item::Priority::Medium,
                vec![joy_core::model::item::Capability::Implement],
            ),
            reminder: None,
            recurrence: None,
            recurrence_tz: None,
            recurrence_anchor: None,
            completed_occurrences: Vec::new(),
            project: None,
            source: None,
            closed_at: None,
            archived: false,
            archived_at: None,
        }
    }

    pub fn is_recurring(&self) -> bool {
        self.recurrence.is_some()
    }

    pub fn is_dispatched(&self) -> bool {
        self.source.is_some()
    }

    /// Complete the current occurrence: record it as an override and advance
    /// the due date to the next occurrence, or close the series if the rule is
    /// exhausted. Returns `NotRecurring` when the task is not a recurring
    /// series with a due date; the caller then does a plain close.
    pub fn complete_occurrence(
        &mut self,
        now: DateTime<Utc>,
    ) -> Result<CompletionResult, crate::recurrence::RecurrenceError> {
        let (Some(rule), Some(due)) = (self.recurrence.clone(), self.item.until) else {
            return Ok(CompletionResult::NotRecurring);
        };
        // Capture the first occurrence as the rule's anchor (DTSTART) so
        // `COUNT`/`UNTIL` bounds stay relative to the start of the series, not
        // the advancing due.
        let anchor = *self.recurrence_anchor.get_or_insert(due);
        self.completed_occurrences.push(CompletedOccurrence {
            occurrence: due,
            completed_at: now,
            comments: Vec::new(),
        });
        self.item.updated = now;
        // Date-only series step in dates; time-bearing series step in UTC
        // datetimes so sub-day FREQ (HOURLY) works without collapsing.
        let next: Option<When> = match (anchor, due) {
            (When::Date(a), When::Date(d)) => {
                crate::recurrence::next_occurrence(&rule, a, d)?.map(When::Date)
            }
            (When::DateTime(a), When::DateTime(d)) => {
                crate::recurrence::next_occurrence_at(&rule, a, d)?.map(When::DateTime)
            }
            // Anchor and current due disagree on the variant (data drift); fall
            // back to the current due as the anchor.
            (_, When::Date(d)) => crate::recurrence::next_occurrence(&rule, d, d)?.map(When::Date),
            (_, When::DateTime(d)) => {
                crate::recurrence::next_occurrence_at(&rule, d, d)?.map(When::DateTime)
            }
        };
        match next {
            Some(n) => {
                self.item.until = Some(n);
                self.item.status = joy_core::model::item::Status::New;
                self.closed_at = None;
                Ok(CompletionResult::Advanced { next: n })
            }
            None => {
                self.item.status = joy_core::model::item::Status::Closed;
                self.closed_at = Some(now);
                Ok(CompletionResult::Ended)
            }
        }
    }

    /// Reopen a single completed occurrence: drop the override and make
    /// that occurrence the current due again, reactivating the series.
    /// Returns whether a matching occurrence was found.
    pub fn reopen_occurrence(&mut self, occurrence: When, now: DateTime<Utc>) -> bool {
        let before = self.completed_occurrences.len();
        self.completed_occurrences
            .retain(|o| o.occurrence != occurrence);
        if self.completed_occurrences.len() == before {
            return false;
        }
        // The reopened occurrence becomes current when it precedes the current
        // due (the series advanced past it or ended).
        if self
            .item
            .until
            .is_none_or(|d| occurrence.instant(Role::Until) < d.instant(Role::Until))
        {
            self.item.until = Some(occurrence);
        }
        self.item.status = joy_core::model::item::Status::New;
        self.closed_at = None;
        self.item.updated = now;
        true
    }
}

/// A Jot project groups tasks by theme or dispatch source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub title: String,

    /// Source workspace for dispatch projects (e.g. "joy:acme/product")
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, TimeZone};

    #[test]
    fn task_new_defaults() {
        let task = Task::new("JOT-0001".into(), "Buy milk".into());
        assert_eq!(task.item.id, "JOT-0001");
        assert_eq!(task.item.title, "Buy milk");
        assert_eq!(task.item.item_type, joy_core::model::item::ItemType::Task);
        assert!(!task.is_recurring());
        assert!(!task.is_dispatched());
    }

    #[test]
    fn task_serialization_roundtrip() {
        let mut task = Task::new("JOT-0001".into(), "Weekly standup".into());
        task.recurrence = Some("FREQ=WEEKLY;BYDAY=MO".into());
        task.item.until = Some(When::Date(NaiveDate::from_ymd_opt(2026, 3, 24).unwrap()));
        task.project = Some("JOT-P-01".into());

        let yaml = serde_yaml_ng::to_string(&task).unwrap();
        let parsed: Task = serde_yaml_ng::from_str(&yaml).unwrap();

        assert_eq!(parsed.item.id, "JOT-0001");
        assert_eq!(parsed.recurrence, Some("FREQ=WEEKLY;BYDAY=MO".into()));
        assert!(parsed.is_recurring());
        assert_eq!(parsed.project, Some("JOT-P-01".into()));
    }

    #[test]
    fn dispatched_task() {
        let mut task = Task::new("JOT-0003".into(), "Review JOY-002A".into());
        task.source = Some("joy:acme/product:JOY-002A".into());
        task.project = Some("JOT-P-03".into());

        assert!(task.is_dispatched());
    }

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn complete_occurrence_advances_a_recurring_series() {
        let now = Utc::now();
        let mut task = Task::new("JOT-1".into(), "Water plants".into());
        task.recurrence = Some("FREQ=DAILY".into());
        task.item.until = Some(When::Date(day(2026, 4, 13)));

        let result = task.complete_occurrence(now).unwrap();
        assert_eq!(
            result,
            CompletionResult::Advanced {
                next: When::Date(day(2026, 4, 14))
            }
        );
        assert_eq!(task.item.until, Some(When::Date(day(2026, 4, 14))));
        assert_eq!(task.completed_occurrences.len(), 1);
        assert_eq!(
            task.completed_occurrences[0].occurrence,
            When::Date(day(2026, 4, 13))
        );
        assert_eq!(task.item.status, joy_core::model::item::Status::New);
        assert!(task.closed_at.is_none());
    }

    #[test]
    fn complete_occurrence_ends_an_exhausted_series() {
        let now = Utc::now();
        let mut task = Task::new("JOT-2".into(), "One last time".into());
        task.recurrence = Some("FREQ=DAILY;COUNT=1".into());
        task.item.until = Some(When::Date(day(2026, 4, 13)));

        let result = task.complete_occurrence(now).unwrap();
        assert_eq!(result, CompletionResult::Ended);
        assert_eq!(task.item.status, joy_core::model::item::Status::Closed);
        assert!(task.closed_at.is_some());
    }

    #[test]
    fn complete_occurrence_on_non_recurring_is_a_noop_signal() {
        let mut task = Task::new("JOT-3".into(), "Buy milk".into());
        task.item.until = Some(When::Date(day(2026, 4, 13)));
        assert_eq!(
            task.complete_occurrence(Utc::now()).unwrap(),
            CompletionResult::NotRecurring
        );
        assert!(task.completed_occurrences.is_empty());
    }

    #[test]
    fn reopen_occurrence_drops_the_override_and_rolls_due_back() {
        let now = Utc::now();
        let mut task = Task::new("JOT-4".into(), "Water plants".into());
        task.recurrence = Some("FREQ=DAILY".into());
        task.item.until = Some(When::Date(day(2026, 4, 13)));
        task.complete_occurrence(now).unwrap(); // -> due `2026-04-14`, override `2026-04-13`

        assert!(task.reopen_occurrence(When::Date(day(2026, 4, 13)), now));
        assert!(task.completed_occurrences.is_empty());
        assert_eq!(task.item.until, Some(When::Date(day(2026, 4, 13))));
        assert_eq!(task.item.status, joy_core::model::item::Status::New);

        assert!(!task.reopen_occurrence(When::Date(day(2026, 1, 1)), now));
    }

    #[test]
    fn complete_occurrence_advances_an_hourly_time_bearing_series() {
        let now = Utc::now();
        let mut task = Task::new("JOT-5".into(), "Health check".into());
        task.recurrence = Some("FREQ=HOURLY".into());
        let anchor = Utc.with_ymd_and_hms(2026, 4, 13, 14, 0, 0).unwrap();
        task.item.until = Some(When::DateTime(anchor));

        let result = task.complete_occurrence(now).unwrap();
        let next = Utc.with_ymd_and_hms(2026, 4, 13, 15, 0, 0).unwrap();
        assert_eq!(
            result,
            CompletionResult::Advanced {
                next: When::DateTime(next)
            }
        );
        assert_eq!(task.item.until, Some(When::DateTime(next)));
        assert_eq!(
            task.completed_occurrences[0].occurrence,
            When::DateTime(anchor)
        );
    }
}
