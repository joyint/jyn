#!/usr/bin/env bats
# A task's due date is the item's `until` (JOY-02E9-C5): the file says
# `until`, the command line still says --until, and a file from before that
# says `due` or `due_date` reads as `until`. The reader of dates is joy's.

load setup

@test "--until writes until into the task file and jyn show reads it back" {
    jyn add "Renew certificate" --until 2026-07-15 >/dev/null
    FILE=$(find .jyn/items -name "*.yaml" | head -1)
    grep -q "^until: 2026-07-15" "$FILE"
    ! grep -q "^due" "$FILE"
    run jyn show "#1"
    [ "$status" -eq 0 ]
    [[ "$output" == *"2026-07-15"* ]]
}

@test "a task file from before says due and reads as until" {
    jyn add "Old one" --until 2026-07-15 >/dev/null
    FILE=$(find .jyn/items -name "*.yaml" | head -1)
    sed_inplace 's/^until:/due:/' "$FILE"
    grep -q "^due: 2026-07-15" "$FILE"
    run jyn ls
    [ "$status" -eq 0 ]
    [[ "$output" == *"Old one"* ]]
    run jyn ls --until 2026-07-15
    [[ "$output" == *"Old one"* ]]
    # written again, it says until
    jyn edit "#1" --priority high >/dev/null
    grep -q "^until: 2026-07-15" "$FILE"
    ! grep -q "^due" "$FILE"
}

@test "the older due_date reads as until too" {
    jyn add "Older one" --until 2026-07-15 >/dev/null
    FILE=$(find .jyn/items -name "*.yaml" | head -1)
    sed_inplace 's/^until:/due_date:/' "$FILE"
    run jyn ls --until 2026-07-15
    [[ "$output" == *"Older one"* ]]
}

@test "--until reads joy's words, yesterday and past offsets included" {
    jyn add "Late" --until yesterday >/dev/null
    jyn add "Later" --until=-3d >/dev/null
    FILE=$(find .jyn/items -name "*late.yaml" | head -1)
    grep -q "^until: $(day_from_today -1)" "$FILE"
    FILE=$(find .jyn/items -name "*later.yaml" | head -1)
    grep -q "^until: $(day_from_today -3)" "$FILE"
    run jyn add "Bad" --until soonish
    [ "$status" -ne 0 ]
}

@test "a day typed as until stays a day, a time typed is that local moment in UTC" {
    TZ=JST-9 jyn add "East" --until 2026-12-01 >/dev/null
    FILE=$(find .jyn/items -name "*east.yaml" | head -1)
    grep -q "^until: 2026-12-01$" "$FILE"
    ! grep -q "23:59" "$FILE"
    # shown as the day, whatever the zone, with no time
    for zone in JST-9 PST8; do
        TZ=$zone run jyn show "#1"
        [[ "$output" == *"Until:"*"2026-12-01"* ]]
        [[ "$output" != *"23:59"* ]]
    done
    on_windows && skip "Windows keeps the zone in its settings, TZ does not change it"
    # a time typed is that local time
    TZ=JST-9 jyn add "Timed" --until "2026-12-01 10:30" >/dev/null
    FILE=$(find .jyn/items -name "*timed.yaml" | head -1)
    grep -q "^until: 2026-12-01T01:30:00Z" "$FILE"
    TZ=JST-9 run jyn show "#2"
    [[ "$output" == *"10:30"* ]]
}

@test "a task from before with a date and no time is the whole local day" {
    jyn add "Old date" >/dev/null
    FILE=$(find .jyn/items -name "*.yaml" | head -1)
    line_before "created:" "due: 2026-12-01" "$FILE"
    TZ=PST8 run jyn ls --until 2026-12-01
    [[ "$output" == *"Old date"* ]]
    TZ=JST-9 run jyn ls --until 2026-12-01
    [[ "$output" == *"Old date"* ]]
    # reading does not rewrite the file
    grep -q "^due: 2026-12-01$" "$FILE"
}

@test "a recurring task keeps its day as a day" {
    jyn add "Water" --until 2026-04-13 --recur "FREQ=DAILY" >/dev/null
    FILE=$(find .jyn/items -name "*.yaml" | head -1)
    grep -q "^until: 2026-04-13$" "$FILE"
}

@test "--due is gone, with no alias" {
    run jyn add "Old word" --due 2026-07-15
    [ "$status" -ne 0 ]
    run jyn add "Fine"
    run jyn edit "#1" --no-due
    [ "$status" -ne 0 ]
    run jyn ls --due today
    [ "$status" -ne 0 ]
}
