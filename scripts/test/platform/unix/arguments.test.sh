#!/bin/sh
# Verifies scripts/platform/unix/arguments.sh, the program of the shell language case of `make test-language`, and writes a PASS or a
# FAIL line for each case, which the shell adapter reads. Its folder declares this test for macOS and Linux.
set -u
program=scripts/platform/unix/arguments.sh
failed=0

written=$(sh "$program" 'one two' three)
expected='one two
three'
if [ "$written" = "$expected" ]; then
  printf 'PASS: each argument is written on a line of its own in its order\n'
else
  printf 'FAIL: each argument is written on a line of its own in its order: %s\n' "$written"; failed=1
fi

if usage=$(sh "$program" 2>&1); then
  printf 'FAIL: a run without an argument exits with the usage: it exited 0 with %s\n' "$usage"; failed=1
else
  status=$?
  if [ "$status" -eq 2 ] && [ "$usage" = 'usage: arguments.sh <argument>...' ]; then
    printf 'PASS: a run without an argument exits with the usage\n'
  else
    printf 'FAIL: a run without an argument exits with the usage: status %s and %s\n' "$status" "$usage"; failed=1
  fi
fi

exit "$failed"
