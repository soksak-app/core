package workbench_test

import (
	"strings"
	"testing"
)

// core.settings.reset takes keys, a list of one or more setting keys, and removes the project override of each key in one write.
// It refuses an empty list, a key that is not declared, and a common-only key, and each refusal names what it refused.

func TestResetRefusesAnEmptyKeyList(t *testing.T) {
	f := viewShell(t)
	err := f.finish("core.settings.reset", map[string]any{"keys": []string{}, "scope": "project"})
	if err == nil || !strings.Contains(err.Error(), "at least one key") {
		t.Fatalf("an empty key list returned %v, want an error saying it needs at least one key", err)
	}
}

func TestResetRefusesAnUndeclaredKeyByName(t *testing.T) {
	f := viewShell(t)
	err := f.finish("core.settings.reset", map[string]any{"keys": []string{"noSuchSetting"}, "scope": "project"})
	if err == nil || !strings.Contains(err.Error(), "noSuchSetting") {
		t.Fatalf("an undeclared key returned %v, want an error naming noSuchSetting", err)
	}
}

func TestResetRefusesACommonOnlyKeyByName(t *testing.T) {
	f := viewShell(t)
	err := f.finish("core.settings.reset", map[string]any{"keys": []string{"memorySaver"}, "scope": "project"})
	if err == nil || !strings.Contains(err.Error(), "memorySaver") {
		t.Fatalf("a common-only key returned %v, want an error naming memorySaver", err)
	}
}

func TestResetRemovesEveryListedOverrideInOneCommand(t *testing.T) {
	f := viewShell(t)
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"gap": 10.0}, "scope": "project"})
	f.run("core.settings.reset", map[string]any{"keys": []string{"gap", "mode"}, "scope": "project"})
	if keys := overriddenKeys(t, f); len(keys) != 0 {
		t.Fatalf("the reset of gap and mode retained overrides: %v", keys)
	}
}

// overriddenKeys returns the overridden keys that core.settings reports to the status.
func overriddenKeys(t *testing.T, f *shellFixture) []any {
	t.Helper()
	observed := status[map[string]any](t, f, "core.settings")
	keys, ok := observed["overridden"].([]any)
	if !ok {
		t.Fatalf("overridden is %T, want an array", observed["overridden"])
	}
	return keys
}

func TestResetRefusesAKeyNamedTwiceByName(t *testing.T) {
	f := viewShell(t)
	err := f.finish("core.settings.reset", map[string]any{"keys": []string{"gap", "gap"}, "scope": "project"})
	if err == nil || !strings.Contains(err.Error(), "gap twice") {
		t.Fatalf("a repeated key returned %v, want an error naming gap", err)
	}
}
