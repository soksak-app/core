package main

// Checks the executable sok: it runs the command of its arguments with the record of the tool and exits with its status
// (docs/spec/cli.md). Each test runs this test binary as a child process whose TestMain runs main with the arguments of the
// test.

import (
	"encoding/json"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

// mainArguments names the variable that holds the arguments of main in a child process, separated by line feeds.
const mainArguments = "SOK_MAIN_TEST_ARGUMENTS"

func TestMain(m *testing.M) {
	if args, ok := os.LookupEnv(mainArguments); ok {
		os.Args = append([]string{"sok"}, strings.Split(args, "\n")...)
		main()
		// main ends the process with the status of the command.
		os.Exit(100)
	}
	os.Exit(m.Run())
}

func runSok(t *testing.T, args ...string) (int, string, string) {
	t.Helper()
	executable, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	child := exec.Command(executable)
	for _, variable := range os.Environ() {
		if !strings.HasPrefix(variable, "SOKSAK_CONFIG_DIR=") {
			child.Env = append(child.Env, variable)
		}
	}
	child.Env = append(child.Env, mainArguments+"="+strings.Join(args, "\n"))
	var stdout, stderr strings.Builder
	child.Stdout, child.Stderr = &stdout, &stderr
	err = child.Run()
	if exit, ok := err.(*exec.ExitError); ok {
		return exit.ExitCode(), stdout.String(), stderr.String()
	}
	if err != nil {
		t.Fatal(err)
	}
	return 0, stdout.String(), stderr.String()
}

// The help of sok is the usage text on the standard output with exit status 0.
// contract: cli.usage.help-prints-the-usage
func TestTheHelpOfSokIsTheUsageText(t *testing.T) {
	status, stdout, stderr := runSok(t, "--config-dir", t.TempDir(), "--help")
	if status != 0 || !strings.HasPrefix(stdout, "usage: sok <command> [options]\n") {
		t.Fatalf("sok --help = %d, stdout %q, stderr %q", status, stdout, stderr)
	}
}

// A command that sok does not know is a usage error with exit status 2, and the run is recorded in the event file of the
// configuration directory that the arguments name. The policy file of the directory stores every level, so the command event,
// which the default policy does not store, is in the file.
// contract: cli.usage.unknown-command-exits-2, cli.log.applies-the-policy-file
func TestAnUnknownCommandExitsWithTheUsageStatusAndIsRecorded(t *testing.T) {
	config := t.TempDir()
	policy := `{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"trace","io":"trace","frame":"trace"}}`
	if err := os.WriteFile(filepath.Join(config, "log-policy.json"), []byte(policy), 0o600); err != nil {
		t.Fatal(err)
	}
	status, stdout, stderr := runSok(t, "--config-dir", config, "nothing")
	if status != 2 || stdout != "" || !strings.HasPrefix(stderr, "sok: unknown command: nothing\nusage: sok <command> [options]\n") {
		t.Fatalf("sok nothing = %d, stdout %q, stderr %q", status, stdout, stderr)
	}
	logs, err := filepath.Glob(filepath.Join(config, "logs", "sok-*.jsonl"))
	if err != nil || len(logs) != 1 {
		t.Fatalf("event files %q, %v; want one", logs, err)
	}
	data, err := os.ReadFile(logs[0])
	if err != nil {
		t.Fatal(err)
	}
	for _, line := range strings.Split(strings.TrimSpace(string(data)), "\n") {
		var event struct {
			Event  string         `json:"event"`
			Fields map[string]any `json:"fields"`
		}
		if err := json.Unmarshal([]byte(line), &event); err != nil {
			t.Fatalf("event line %q: %v", line, err)
		}
		if event.Event == "sok.command" {
			if event.Fields["name"] != "nothing" || event.Fields["status"] != 2.0 || event.Fields["ok"] != false {
				t.Fatalf("sok.command fields = %v", event.Fields)
			}
			return
		}
	}
	t.Fatalf("no sok.command event in %s", data)
}
