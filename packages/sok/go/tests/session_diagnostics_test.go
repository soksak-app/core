//go:build diagnostics

package tests

// The checks of `sok session` and `sok diagnostics` of a diagnostic build, which sends the methods of the prefix diagnostics. as
// any other method (docs/spec/cli.md#session).

import (
	"encoding/json"
	"reflect"
	"testing"
)

// contract: cli.session.diagnostic-methods-only-in-diagnostic-builds
func TestTheSessionOfADiagnosticBuildSendsADiagnosticMethod(t *testing.T) {
	p := playCase(t, "sok-session-diagnostic-method")
	sends, answers := caseLines(t, p)
	s := startSokSession(t, p.configDir)
	for _, line := range sends {
		s.write(line)
	}
	for n, want := range answers {
		if got := s.read(); !reflect.DeepEqual(got, want) {
			t.Fatalf("line %d of sok session = %v, the case states %v", n+1, got, want)
		}
	}
	if code := s.end(); code != 0 || s.stderr.Len() != 0 {
		t.Fatalf("sok session ended with status %d and standard error %q", code, s.stderr.String())
	}
}

// contract: cli.session.diagnostic-methods-only-in-diagnostic-builds
func TestTheDiagnosticsCommandSendsTheMethodWithItsParams(t *testing.T) {
	p := playCase(t, "sok-session-diagnostic-method")
	code, stdout, stderr := run("diagnostics", "diagnostics.capture.still", "--params", `{"window":"main"}`, "--config-dir", p.configDir)
	var result map[string]any
	if code != 0 || stderr != "" || json.Unmarshal([]byte(stdout), &result) != nil || result["path"] != p.variables["path"] {
		t.Fatalf("code %d stdout %q stderr %q", code, stdout, stderr)
	}
}

// contract: cli.session.diagnostic-methods-only-in-diagnostic-builds
func TestTheDiagnosticsCommandTakesOnlyADiagnosticMethodAndAnObject(t *testing.T) {
	for _, args := range [][]string{
		{"diagnostics", "windows.list"},
		{"diagnostics", "diagnostics."},
		{"diagnostics", "diagnostics.capture.still", "--params", "[1]"},
		{"diagnostics", "diagnostics.capture.still", "--params", "null"},
		{"diagnostics"},
	} {
		code, stdout, _ := run(append(args, "--config-dir", t.TempDir())...)
		if code != 2 || stdout != "" {
			t.Fatalf("%v: code %d stdout %q", args, code, stdout)
		}
	}
}
