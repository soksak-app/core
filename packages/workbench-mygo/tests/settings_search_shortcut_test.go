package workbench_test

import (
	"math"
	"slices"
	"strings"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// A Search with a shortcut draws the key of the shortcuts.json entry whose command is its name as macOS key text, set-kbd-h high and
// set-kbd-x from the end of the field, as the design draws ⌘F; a Search without a shortcut draws no hint (docs/spec/settings.md#controls).
func TestADeclaredSearchDrawsTheKeyOfItsShortcut(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Search","label":"찾기","command":"core.settings-tab.find","shortcut":"core.home.search.focus"},`+
		`{"component":"Search","label":"고르기","command":"core.settings.open"}`)
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	height, _ := declared.Metric("set-kbd-h")
	end, _ := declared.Metric("set-kbd-x")
	field := f.box("core.settings-tab.find", "core.settings-tab.find")
	hint, ok := nodeLabeled(f.tester.ElementTree(), "⌘O")
	if !ok {
		t.Fatalf("the Search with the shortcut core.home.search.focus draws no ⌘O: %q", f.tester.Texts())
	}
	if math.Abs(float64(hint.Bounds.H)-height) > 0.01 {
		t.Errorf("the hint is %v high, want set-kbd-h %v", hint.Bounds.H, height)
	}
	if got := field.X + field.W - hint.Bounds.X - hint.Bounds.W; math.Abs(float64(got)-end) > 0.01 {
		t.Errorf("the hint ends %v before the end of the field, want set-kbd-x %v", got, end)
	}
	if hint.Bounds.Y < field.Y || hint.Bounds.Y+hint.Bounds.H > field.Y+field.H {
		t.Errorf("the hint %+v stands outside the field %+v", hint.Bounds, field)
	}
	if count := strings.Count(strings.Join(f.tester.Texts(), "\n"), "⌘"); count != 1 {
		t.Errorf("the page draws %d key texts; only the Search with a shortcut draws one", count)
	}
}

// A shortcut name that no shortcuts.json entry has, or that more than one key has, refuses the page with an error that names it.
func TestAShortcutNameWithoutOneKeyRefusesThePage(t *testing.T) {
	for name, want := range map[string]string{
		"core.probe.none":     "the shortcut core.probe.none has no key in shortcuts.json",
		"core.sidebar.toggle": "the shortcut core.sidebar.toggle has 4 keys in shortcuts.json",
	} {
		stored := acme()
		stored.installed = strings.Replace(acmeDocument, `"items":[`, `"items":[{"component":"Search","label":"찾기","command":"core.settings-tab.find","shortcut":"`+name+`"},`, 1)
		f := startedShell(t, stored)
		f.runQuiet("core.settings.open", nil)
		f.runQuiet("core.settings-tab.plugin", map[string]any{"plugin": "acme"})
		f.pending.drain(f.t)
		f.tester.Frame()
		if shown := f.shownErrors(); !slices.ContainsFunc(shown, func(text string) bool { return strings.Contains(text, want) }) {
			t.Errorf("the shortcut %s showed no error %q: %q", name, want, shown)
		}
	}
}
