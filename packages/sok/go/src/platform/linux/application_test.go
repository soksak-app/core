//go:build linux

package linux

// Checks the start of an application folder on Linux (docs/spec/installation.md#application-forms).

import (
	"os"
	"path/filepath"
	"slices"
	"strings"
	"syscall"
	"testing"
)

// startedApplication writes an application folder whose executable writes its arguments, whether it leads its session and the
// activation variables of its environment to a named pipe, and returns the folder and a function that reads those lines. The
// read blocks until the started executable opens the pipe, so the test waits for the start without a timer.
func startedApplication(t *testing.T) (string, func() []string) {
	t.Helper()
	folder := filepath.Join(t.TempDir(), "soksak")
	if err := os.MkdirAll(folder, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(folder, "version"), []byte("0.0.9\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	pipe := filepath.Join(t.TempDir(), "started")
	if err := syscall.Mkfifo(pipe, 0o600); err != nil {
		t.Fatal(err)
	}
	script := `#!/bin/sh
set -- "$@" "$(cut -d ' ' -f 6 /proc/$$/stat)"
{
  for argument in "$@"; do printf 'argument %s\n' "$argument"; done
  printf 'pid %s\n' "$$"
  printf 'DESKTOP_STARTUP_ID %s\n' "${DESKTOP_STARTUP_ID-unset}"
  printf 'XDG_ACTIVATION_TOKEN %s\n' "${XDG_ACTIVATION_TOKEN-unset}"
} > ` + pipe + "\n"
	if err := os.WriteFile(filepath.Join(folder, "sok-fixture"), []byte(script), 0o755); err != nil {
		t.Fatal(err)
	}
	read := func() []string {
		data, err := os.ReadFile(pipe)
		if err != nil {
			t.Fatal(err)
		}
		return strings.Split(strings.TrimSuffix(string(data), "\n"), "\n")
	}
	return folder, read
}

// started checks the lines of a started fixture: the arguments, then the session as the last argument, which must be the pid
// of the fixture because the start makes it the leader of a new session, and then the activation variables.
func started(t *testing.T, lines []string, arguments []string, startup, token string) {
	t.Helper()
	if len(lines) != len(arguments)+4 {
		t.Fatalf("the application wrote %q", lines)
	}
	for index, argument := range arguments {
		if lines[index] != "argument "+argument {
			t.Fatalf("the application wrote %q, want the arguments %q", lines, arguments)
		}
	}
	session := strings.TrimPrefix(lines[len(arguments)], "argument ")
	if pid := strings.TrimPrefix(lines[len(arguments)+1], "pid "); session != pid {
		t.Fatalf("the application runs in session %s, want its own session %s", session, pid)
	}
	if want := []string{"DESKTOP_STARTUP_ID " + startup, "XDG_ACTIVATION_TOKEN " + token}; !slices.Equal(lines[len(arguments)+2:], want) {
		t.Fatalf("the application has the activation variables %q, want %q", lines[len(arguments)+2:], want)
	}
}

// A start without activation gives the application the arguments in a new session and no activation variable, so the
// window manager or the compositor keeps the active window; a start with activation passes the variables of sok.
// contract: sok.linux.start-without-activation-passes-no-activation-variable
func TestTheStartWithoutActivationPassesNoActivationVariable(t *testing.T) {
	t.Setenv("DESKTOP_STARTUP_ID", "launcher_TIME42")
	t.Setenv("XDG_ACTIVATION_TOKEN", "token")
	arguments := []string{"--config-dir", "/config with space"}
	folder, read := startedApplication(t)
	if err := (linux{}).OpenApplication(folder, arguments, false); err != nil {
		t.Fatal(err)
	}
	started(t, read(), arguments, "unset", "unset")
	folder, read = startedApplication(t)
	if err := (linux{}).OpenApplication(folder, arguments, true); err != nil {
		t.Fatal(err)
	}
	started(t, read(), arguments, "launcher_TIME42", "token")
}
