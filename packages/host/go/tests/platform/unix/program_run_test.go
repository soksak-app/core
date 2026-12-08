//go:build unix

package unix

import (
	"context"
	"os"
	"path/filepath"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// A regular file without an execute bit is a candidate of the PATH that execve refuses with EACCES: the lookup passes it to the
// next folder, and the run fails with the denial of that candidate when no later folder holds the program. Windows keeps no
// execute bit; a file under a program file name of Windows is a program by its extension (docs/spec/native-surfaces.md#program-runs).
// contract: program.run.path-lookup-passes-as-exec
func TestProgramRunPassesOverAFileWithoutAnExecuteBit(t *testing.T) {
	project := t.TempDir()
	plain := filepath.Join(project, "plain")
	if err := os.Mkdir(plain, 0o755); err != nil {
		t.Fatal(err)
	}
	candidate := filepath.Join(plain, "soksak-run-tool")
	if err := os.WriteFile(candidate, []byte("#!/bin/sh\necho plain\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	if err := os.Chmod(candidate, 0o644); err != nil {
		t.Fatal(err)
	}
	tools := filepath.Join(project, "tools")
	if err := os.Mkdir(tools, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(tools, "soksak-run-tool"), []byte("#!/bin/sh\necho found\n"), 0o755); err != nil {
		t.Fatal(err)
	}
	run := host.ProgramRun{
		Name: "run", Program: "soksak-run-tool", Directory: project,
		Environment: []string{"PATH=" + plain + string(os.PathListSeparator) + tools},
	}
	outcome, err := host.RunProgram(context.Background(), run)
	if err != nil || outcome.Stdout != "found\n" {
		t.Fatalf("stdout %q error %v, want the program of the later folder", outcome.Stdout, err)
	}
	run.Environment = []string{"PATH=" + plain}
	_, err = host.RunProgram(context.Background(), run)
	if want := "program soksak-run-tool: permission denied: " + candidate; err == nil || err.Error() != want {
		t.Fatalf("error %v, want %q", err, want)
	}
}
