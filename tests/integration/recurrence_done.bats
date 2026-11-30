#!/usr/bin/env bats
# Recurring task completion (date-only default case + hourly). JOT-000A / JOT-0006.
#
# TDD spec for the default CLI commands. Each test is `skip`-disarmed and
# armed (skip removed) as its implementation lands, so the suite stays
# green meanwhile. Edge cases (DST, skip/EXDATE) are out of scope per
# JYN-000A-B1; comments on occurrences are tracked separately (JYN-000B-6B).

load setup

@test "done records each completed occurrence and the series keeps advancing" {
    jyn add "Water plants" --until 2026-04-13 --recur "FREQ=DAILY" >/dev/null

    jyn done "#1" >/dev/null   # completes 2026-04-13, advances to 2026-04-14
    jyn done "#1" >/dev/null   # completes 2026-04-14, advances to 2026-04-15

    run jyn ls --closed
    [ "$status" -eq 0 ]
    [[ "$output" == *"#1@2026-04-13"* ]]
    [[ "$output" == *"#1@2026-04-14"* ]]
}

@test "show lists completed occurrences under a dedicated section" {
    jyn add "Water plants" --until 2026-04-13 --recur "FREQ=DAILY" >/dev/null
    jyn done "#1" >/dev/null

    run jyn show "#1"
    [ "$status" -eq 0 ]
    [[ "$output" == *"Completed occurrences"* ]]
}

@test "reopen addresses and removes a single occurrence by date" {
    jyn add "Water plants" --until 2026-04-13 --recur "FREQ=DAILY" >/dev/null
    jyn done "#1" >/dev/null

    run jyn reopen "#1@2026-04-13"
    [ "$status" -eq 0 ]

    run jyn ls --closed
    [ "$status" -eq 0 ]
    [[ "$output" != *"#1@2026-04-13"* ]]
}

@test "completing the final occurrence closes the series; further done fails" {
    jyn add "One last time" --until 2026-04-13 --recur "FREQ=DAILY;COUNT=1" >/dev/null

    run jyn done "#1"
    [ "$status" -eq 0 ]

    run jyn done "#1"
    [ "$status" -ne 0 ]
}

@test "hourly recurrence with an end advances by the hour, then closes" {
    # A time-of-day on --until makes the series sub-day (hourly); occurrences
    # are addressed with the time. TZ fixed so the displayed time is stable.
    export TZ=UTC
    jyn add "Health check" --until "2026-04-13 14:00" --recur "FREQ=HOURLY;COUNT=3" >/dev/null

    jyn done "#1" >/dev/null   # completes 14:00, advances to 15:00
    jyn done "#1" >/dev/null   # completes 15:00, advances to 16:00

    run jyn ls --closed
    [ "$status" -eq 0 ]
    [[ "$output" == *"#1@2026-04-13T14:00"* ]]
    [[ "$output" == *"#1@2026-04-13T15:00"* ]]

    run jyn done "#1"          # completes 16:00, exhausts COUNT=3, closes
    [ "$status" -eq 0 ]

    run jyn done "#1"          # nothing left to complete
    [ "$status" -ne 0 ]
}

@test "closed views render occurrences inside the single task table" {
    jyn add "Water plants" --until 2026-04-13 --recur "FREQ=DAILY" >/dev/null
    jyn add "Old chore" >/dev/null
    jyn close 2 >/dev/null
    jyn done "#1" >/dev/null

    run jyn ls -a
    [ "$status" -eq 0 ]
    # One table: a single header row, no separate occurrences section.
    [ "$(grep -c "TITLE" <<<"$output")" -eq 1 ]
    [[ "$output" != *"DONE"* ]]
    # The occurrence row sits in the main table, its date in UNTIL.
    [[ "$output" == *"#1@2026-04-13"* ]]
    # Single combined footer.
    [[ "$output" == *"2 tasks, 1 occurrence"* ]]
}

@test "closed view with only occurrences counts just those in the footer" {
    jyn add "Water plants" --until 2026-04-13 --recur "FREQ=DAILY" >/dev/null
    jyn done "#1" >/dev/null

    run jyn ls --closed
    [ "$status" -eq 0 ]
    [ "$(grep -c "TITLE" <<<"$output")" -eq 1 ]
    [[ "$output" == *"1 occurrence"* ]]
    [[ "$output" != *"0 tasks"* ]]
}
