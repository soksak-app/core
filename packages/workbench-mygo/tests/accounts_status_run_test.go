package workbench_test

import (
	"context"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// realAccountRuns answers the account host calls of a test with real processes: accountRun starts the program that the test
// names, through host.RunProgram, the runner of the host, and answers its exit status and output as the host answers them.
// accountHomes answers the folder of the test, so the status program receives a home that exists on disk.
type realAccountRuns struct {
	folder  string
	program string
}

func (r *realAccountRuns) calls() map[string]workbench.HostCall {
	return map[string]workbench.HostCall{
		"accountHomes": func(context.Context, json.RawMessage) (any, error) {
			return map[string]any{"folder": r.folder, "names": []string{"work"}}, nil
		},
		"accountRun": func(_ context.Context, argument json.RawMessage) (any, error) {
			var request struct {
				Name string   `json:"name"`
				Args []string `json:"args"`
			}
			if err := json.Unmarshal(argument, &request); err != nil {
				return nil, err
			}
			outcome, err := host.RunProgram(context.Background(), host.ProgramRun{
				Name: request.Name, Program: r.program, Args: request.Args, Directory: r.folder,
				Environment: []string{"PATH=/usr/bin:/bin", statusProgramVariable + "=1"},
			})
			if err != nil {
				return nil, err
			}
			return map[string]any{"code": outcome.Code, "stdout": outcome.Stdout, "stderr": outcome.Stderr,
				"truncated": map[string]any{"stdout": outcome.StdoutTruncated, "stderr": outcome.StderrTruncated}}, nil
		},
		"accountRunCancel": func(context.Context, json.RawMessage) (any, error) { return nil, nil },
	}
}

// statusProgramVariable makes the test executable the status program of the test (TestMain): a program that this package builds
// runs on every system, where a shell script runs on none without a shell.
const statusProgramVariable = "SOKSAK_TEST_STATUS_PROGRAM"

// runStatusProgram is the status program of the test, which receives the kind and the home of its account: it prints a logged-in state
// when the home holds the file ready, and otherwise fails with exit status 1 and a last line of its error output.
func runStatusProgram(args []string) int {
	if len(args) != 2 {
		fmt.Fprintf(os.Stderr, "the status program takes the kind and the home, not %q\n", args)
		return 2
	}
	if _, err := os.Stat(filepath.Join(args[1], "ready")); err != nil {
		fmt.Fprintln(os.Stderr, "not logged in")
		return 1
	}
	fmt.Print(`{"login":true,"source":null,"until":null,"usage":[]}`)
	return 0
}

// statusProgram is the path of the status program of the test: the test executable, which the variable statusProgramVariable makes
// that program.
func statusProgram(t *testing.T) string {
	t.Helper()
	executable, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	return executable
}

// TestAFailedStatusRunShowsItsErrorInTheRowUntilARunReadsTheState runs the status program of an account for real: the first run fails
// with exit status 1, so the row shows the failure as its error and the status carries it; once the home holds ready, the next
// status run reads the state, and the error is removed (docs/spec/plugins.md#accounts).
func TestAFailedStatusRunShowsItsErrorInTheRowUntilARunReadsTheState(t *testing.T) {
	home := t.TempDir()
	if err := os.Mkdir(filepath.Join(home, "work"), 0o755); err != nil {
		t.Fatal(err)
	}
	runs := &realAccountRuns{folder: home, program: statusProgram(t)}
	stored := acme()
	// The manifest of the status fixture names its maker, which docs/spec/plugins.md requires of every plugin.json.
	stored.installed = strings.Replace(accountsDocument, `"manifest":{"maker": "acme", "id":"agents"`, `"manifest":{"maker":"acme","id":"agents"`, 1)
	stored.extra = runs.calls()
	stored.pluginData = map[string]map[string]any{"agents": {"accounts": map[string]any{"format": 1, "value": []map[string]any{{"id": "work", "kind": "claude"}}}}}
	f := newShell(t, stored)
	const failure = "account work: account-status exited with 1: not logged in"

	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.shell.Registry().RunLater("core.settings-tab.plugin", json.RawMessage(`{"plugin":"agents"}`), func(any, error) {})
	if records := f.shownRecords(); len(records) != 1 || records[0] != (shownRecord{"settings agents", failure}) {
		t.Fatalf("the failed status run shows %+v", records)
	}
	f.settle()
	status := f.accounts()
	if len(status.Accounts) != 1 || status.Accounts[0].Error == nil || *status.Accounts[0].Error != failure {
		t.Fatalf("core.accounts after the failed run %+v", status)
	}
	rows := f.control("core.settings-tab.account")
	if len(rows) != 1 || rows[0].Label != "work claude -"+failure+"work 계정 제거" {
		t.Fatalf("the row after the failed run %q", accountRowLabels(rows))
	}

	if err := os.WriteFile(filepath.Join(home, "work", "ready"), nil, 0o644); err != nil {
		t.Fatal(err)
	}
	f.shell.Event("window-active", nil)
	f.settle()
	status = f.accounts()
	if len(status.Accounts) != 1 || status.Accounts[0].Error != nil || status.Accounts[0].Login == nil || !*status.Accounts[0].Login {
		t.Fatalf("core.accounts after the run that read the state %+v", status)
	}
	rows = f.control("core.settings-tab.account")
	if len(rows) != 1 || rows[0].Label != "work claude 로그인됨로그아웃work 계정 제거" {
		t.Fatalf("the row after the run that read the state %q", accountRowLabels(rows))
	}
}

// accountRowLabels returns the labels of the account rows, for a failure message.
func accountRowLabels(rows []accountControl) []string {
	labels := make([]string, len(rows))
	for i, row := range rows {
		labels[i] = row.Label
	}
	return labels
}
