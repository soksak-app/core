//go:build unix

package unix

// Checks that the hook command of macOS and Linux runs the sok that the host of the configuration directory links there
// (docs/spec/agent-roles.md#session-restart-hook). The Windows host writes no such link, and its hook entries run the sok of PATH.

import (
	"bytes"
	"encoding/json"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"testing"
)

// sharedHookCommand is the command of the hook of docs/spec/cases/setup/hook-files.json, found by walking up from this source file.
func sharedHookCommand(t *testing.T) string {
	t.Helper()
	_, here, _, ok := runtime.Caller(0)
	if !ok {
		t.Fatal("the source file of the test is unknown")
	}
	for dir := filepath.Dir(here); ; dir = filepath.Dir(dir) {
		data, err := os.ReadFile(filepath.Join(dir, "docs", "spec", "cases", "setup", "hook-files.json"))
		if err == nil {
			var doc struct {
				Command string `json:"command"`
			}
			if err := json.Unmarshal(data, &doc); err != nil || doc.Command == "" {
				t.Fatalf("hook-files.json holds no command: %v", err)
			}
			return doc.Command
		}
		if filepath.Dir(dir) == dir {
			t.Fatalf("no folder above %s holds docs/spec/cases/setup/hook-files.json", here)
		}
	}
}

// recordingSok writes an executable at path that prints its name and its arguments, standing in for the sok that the hook runs.
func recordingSok(t *testing.T, path, name string) {
	t.Helper()
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, []byte("#!/bin/sh\necho "+name+" \"$@\"\n"), 0o755); err != nil {
		t.Fatal(err)
	}
}

// contract: cli.role.hook-runs-the-sok-of-the-configuration-directory
func TestHookCommandRunsTheSokOfTheConfigurationDirectory(t *testing.T) {
	config := filepath.Join(t.TempDir(), "Application Support", "app")
	onPath := filepath.Join(t.TempDir(), "bin")
	recordingSok(t, filepath.Join(onPath, "sok"), "path")
	// The sok of the configuration directory runs, and not the sok of PATH.
	recordingSok(t, filepath.Join(config, "sok"), "config")
	cmd := exec.Command("/bin/sh", "-c", sharedHookCommand(t))
	cmd.Env = []string{"HOME=" + t.TempDir(), "PATH=" + onPath + ":/usr/bin:/bin", "SOKSAK_CONFIG_DIR=" + config}
	var stdout, stderr bytes.Buffer
	cmd.Stdout, cmd.Stderr = &stdout, &stderr
	if err := cmd.Run(); err != nil || stdout.String() != "config role identity --soksak-hook\n" || stderr.Len() != 0 {
		t.Fatalf("err %v stdout %q stderr %q", err, stdout.String(), stderr.String())
	}
}
