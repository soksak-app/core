//go:build !diagnostics

package tests

// The checks of `sok session` and `sok diagnostics` of the sok that is not a diagnostic build, which sends no method of the prefix
// diagnostics. (docs/spec/cli.md#session).

import (
	"reflect"
	"strings"
	"testing"
)

// contract: cli.session.diagnostic-methods-only-in-diagnostic-builds
func TestTheSessionOfARegularBuildRefusesADiagnosticMethod(t *testing.T) {
	p := playCase(t, "no-request")
	s := startSokSession(t, p.configDir)
	s.write(`{"jsonrpc":"2.0","id":"d1","method":"diagnostics.capture.still","params":{"window":"main"}}`)
	want := map[string]any{"jsonrpc": "2.0", "id": "d1", "error": map[string]any{
		"code": float64(-32601), "message": "diagnostics.capture.still needs a diagnostic build of sok"}}
	if got := s.read(); !reflect.DeepEqual(got, want) {
		t.Fatalf("sok session answered %v, want %v", got, want)
	}
	if code := s.end(); code != 0 || s.stderr.Len() != 0 {
		t.Fatalf("sok session ended with status %d and standard error %q", code, s.stderr.String())
	}
	if methods := p.methods(); len(methods) != 0 {
		t.Fatalf("sok session sent %v", methods)
	}
}

// contract: cli.session.diagnostic-methods-only-in-diagnostic-builds
func TestTheDiagnosticsCommandOfARegularBuildIsAUsageError(t *testing.T) {
	p := playCase(t, "no-request")
	code, stdout, stderr := run("diagnostics", "diagnostics.capture.still", "--params", `{"window":"main"}`, "--config-dir", p.configDir)
	if code != 2 || stdout != "" || !strings.HasPrefix(stderr, "sok: diagnostics.capture.still needs a diagnostic build of sok\n") {
		t.Fatalf("code %d stdout %q stderr %q", code, stdout, stderr)
	}
}
