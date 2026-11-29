#!/usr/bin/env bats
# A task's due date is the item's `until` (JOY-02E9-C5): the file says
# `until`, the command line still says --due, and a file from before that
# says `due` or `due_date` reads as `until`. The reader of dates is joy's.

load setup

@test "--due writes until into the task file and jyn show reads it back" {
    jyn add "Renew certificate" --due 2026-07-15 >/dev/null
    FILE=$(find .jyn/items -name "*.yaml" | head -1)
    grep -q "^until: 2026-07-15" "$FILE"
    ! grep -q "^due" "$FILE"
    run jyn show "#1"
    [ "$status" -eq 0 ]
    [[ "$output" == *"2026-07-15"* ]]
}

@test "a task file from before says due and reads as until" {
    jyn add "Old one" --due 2026-07-15 >/dev/null
    FILE=$(find .jyn/items -name "*.yaml" | head -1)
    sed -i 's/^until:/due:/' "$FILE"
    grep -q "^due: 2026-07-15" "$FILE"
    run jyn ls
    [ "$status" -eq 0 ]
    [[ "$output" == *"Old one"* ]]
    run jyn ls --due 2026-07-15
    [[ "$output" == *"Old one"* ]]
    # written again, it says until
    jyn edit "#1" --priority high >/dev/null
    grep -q "^until: 2026-07-15" "$FILE"
    ! grep -q "^due" "$FILE"
}

@test "the older due_date reads as until too" {
    jyn add "Older one" --due 2026-07-15 >/dev/null
    FILE=$(find .jyn/items -name "*.yaml" | head -1)
    sed -i 's/^until:/due_date:/' "$FILE"
    run jyn ls --due 2026-07-15
    [[ "$output" == *"Older one"* ]]
}

@test "--due reads joy's words, yesterday and past offsets included" {
    jyn add "Late" --due yesterday >/dev/null
    jyn add "Later" --due=-3d >/dev/null
    FILE=$(find .jyn/items -name "*late.yaml" | head -1)
    grep -q "^until: $(date -d yesterday +%Y-%m-%d)" "$FILE"
    FILE=$(find .jyn/items -name "*later.yaml" | head -1)
    grep -q "^until: $(date -d '-3 days' +%Y-%m-%d)" "$FILE"
    run jyn add "Bad" --due soonish
    [ "$status" -ne 0 ]
}
