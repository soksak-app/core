package workbench_test

import (
	"math"
	"slices"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// declaredPluginPage opens the page of the plugin acme whose settings declare items as the items of its first section.
func declaredPluginPage(t *testing.T, items string) *shellFixture {
	t.Helper()
	stored := acme()
	stored.installed = strings.Replace(acmeDocument, `"items":[`, `"items":[`+items+`,`, 1)
	f := startedShell(t, stored)
	f.runQuiet("core.settings.open", nil)
	f.runQuiet("core.settings-tab.plugin", map[string]any{"plugin": "acme"})
	f.settle()
	return f
}

// The list of a Select shows the label of each declared value and the hint of a value that declares one, as the web select lists them
// (docs/spec/settings.md#controls).
func TestTheListOfADeclaredSelectShowsTheLabelAndTheHintOfEachValue(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Select","label":"모델","key":"model","default":"m1","values":[{"value":"m1","label":"Model one","hint":"fast"},`+
		`{"value":"m2","label":"Model two"},{"value":"m3","label":"Model three","hint":"large"},{"value":"m4","label":"Model four"}]}`)
	f.click("core.settings-tab.choice", "acme.model")
	texts := f.tester.Texts()
	for _, want := range []string{"Model one", "fast", "Model two", "Model three", "large", "Model four"} {
		if !slices.Contains(texts, want) {
			t.Fatalf("the open select of acme.model shows no %q: %q", want, texts)
		}
	}
	if slices.Contains(texts, "m2") {
		t.Fatalf("the open select of acme.model shows the value m2 in place of its label: %q", texts)
	}
}

// exposedNodesOf returns every node of the element name in tree order.
func exposedNodesOf(nodes []ui.ElementNode, name string) []ui.ElementNode {
	var found []ui.ElementNode
	for _, node := range nodes {
		if exposed, ok := node.Key.(workbench.Exposed); ok && exposed.Name == name {
			found = append(found, node)
		}
		found = append(found, exposedNodesOf(node.Children, name)...)
	}
	return found
}

// A Button that declares an icon draws the icon before its label, so it is wider than the Button of the same label without an icon by
// the icon size and the button gap of the declaration (docs/spec/settings.md#controls).
func TestADeclaredButtonDrawsItsIconBeforeItsLabel(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Button","label":"추가","icon":"settings-plus","command":"core.settings.open"},`+
		`{"component":"Button","label":"추가","command":"core.settings.open"}`)
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	icon, _ := declared.Metric("set-menu-icon")
	gap, _ := declared.Metric("set-btn-gap")
	buttons := exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.button")
	if len(buttons) != 2 {
		t.Fatalf("the page of acme has %d buttons; want 2: %q", len(buttons), f.tester.Texts())
	}
	if got := float64(buttons[0].Bounds.W - buttons[1].Bounds.W); math.Abs(got-(icon+gap)) > 0.5 {
		t.Fatalf("the button with the icon is %v wider than the one without; want the icon %v and the gap %v", got, icon, gap)
	}
}
