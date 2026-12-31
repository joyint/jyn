#!/usr/bin/env bats

load setup

@test "jyn tutorial prints the user tutorial" {
    run jyn tutorial
    [ "$status" -eq 0 ]
    [[ "$output" == *"Jyn Tutorial"* ]]
    [[ "$output" == *"Capturing Tasks"* ]]
    [[ "$output" == *"Listing Tasks"* ]]
    [[ "$output" == *"Where Jyn Stores Your Tasks"* ]]
    [[ "$output" == *"Configuration"* ]]
}

@test "jyn tutorial documents the upward .jyn search" {
    run jyn tutorial
    [ "$status" -eq 0 ]
    [[ "$output" == *".jyn"* ]]
    [[ "$output" == *"upward"* ]]
}

@test "jyn tutorial --help describes the command" {
    run jyn tutorial --help
    [ "$status" -eq 0 ]
    [[ "$output" == *"tutorial"* ]]
    [[ "$output" == *"--interactive"* ]]
}
