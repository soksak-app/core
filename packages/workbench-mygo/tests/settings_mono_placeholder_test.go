package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// uiWidth is the width of the text in the UI font of the declaration at the chrome size name, as a plain tester lays it out.
func uiWidth(t *testing.T, text, size string) float32 {
	t.Helper()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	points, _ := declared.Metric(size)
	plain := ui.NewTester(func(c *ui.Context) {
		ui.Row(c).Children(func() { ui.Text(c, text).FontSize(float32(points)).Font(declared.ChromeValue("ui-font")) })
	}, 1000, 100)
	node, ok := nodeLabeled(plain.ElementTree(), text)
	if !ok {
		t.Fatalf("no plain element of %q", text)
	}
	return node.Bounds.W
}

// A mono Text field draws the value that a person types in the UI mono font, and its placeholder, a hint and no code, in the UI font
// at the size of the field (docs/spec/settings.md#controls): the empty identifier field of the new account row shows 새 계정 식별자
// as wide as the UI font draws it, where the spaces of the mono font draw it wider, and the typed identifier as wide as the mono font
// draws it. The ink of a text is its width less the side bearings of its first and last letters.
func TestAMonoTextFieldDrawsItsPlaceholderInTheUIFont(t *testing.T) {
	host := &accountsHost{runs: []accountAnswer{{stdout: loggedOut}}}
	f := accountsShell(t, host, []map[string]any{{"id": "work", "kind": "claude"}})
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.run("core.settings-tab.plugin", map[string]any{"plugin": "agents"})
	f.settle()
	const placeholder = "새 계정 식별자"
	ink, want, mono := fieldInk(f, f.box("core.settings-tab.account-id", "")), uiWidth(t, placeholder, "set-text-sm"), monoWidth(t, placeholder, "set-text-sm")
	if math.Abs(float64(ink-want)) > 2.5 {
		t.Errorf("the placeholder %s draws %v wide; in the UI font it is %v, in the mono font %v", placeholder, ink, want, mono)
	}
	f.run("core.settings-tab.account-id", map[string]any{"plugin": "agents", "id": "probe"})
	f.settle()
	if ink, want := fieldInk(f, f.box("core.settings-tab.account-id", "")), monoWidth(t, "probe", "set-text-sm"); math.Abs(float64(ink-want)) > 2.5 {
		t.Errorf("the identifier probe draws %v wide; in the mono font it is %v", ink, want)
	}
}
