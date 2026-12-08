#!/bin/sh
# Writes each argument on a line of its own, in their order, and exits with 2 and the usage on standard error without an argument.
# The program of the shell language case of `make test-language` on macOS and Linux (scripts/language-test-cases.json): shell is an
# implementation language of those systems, whose tests the shell adapter reads by their PASS lines.
[ "$#" -gt 0 ] || { echo 'usage: arguments.sh <argument>...' >&2; exit 2; }
for argument in "$@"; do
  printf '%s\n' "$argument"
done
