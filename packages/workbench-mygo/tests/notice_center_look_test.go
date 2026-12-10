package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The read-all control of the open center is an icon of the head, so its label is not a text.
func TestTheCenterReadAllIsAnIconNotAText(t *testing.T) {
	f := layoutShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	if err := f.finish("core.notices.add", map[string]any{"card": f.tabbedCards()[0], "kind": "info", "title": "Shown"}); err != nil {
		t.Fatal(err)
	}
	f.click("core.chrome.notices", "")
	f.settle()
	// The icon carries the read-all label as its accessible name; a drawn text that equals the label would be a drawn text button.
	for _, text := range f.tester.Texts() {
		if text == "모두 읽음" {
			t.Fatalf("the center draws the text button 모두 읽음; the read-all control is an icon, and the texts are %q", f.tester.Texts())
		}
	}
}

// The foot states the lifetime rule without a trailing period.
func TestTheCenterFootStatesTheRuleWithoutAPeriod(t *testing.T) {
	f := layoutShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	f.click("core.chrome.notices", "")
	f.settle()
	if f.tester.HasText("오류는 지울 때까지, 나머지는 7일 동안 남는다.") {
		t.Fatalf("the foot ends the rule with a period; the texts are %q", f.tester.Texts())
	}
	if !f.tester.HasText("오류는 지울 때까지, 나머지는 7일 동안 남는다") {
		t.Fatalf("the foot shows no lifetime rule; the texts are %q", f.tester.Texts())
	}
}

// An empty center shows the bell above the text of its filter.
func TestTheEmptyCenterShowsTheEmptyState(t *testing.T) {
	f := layoutShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	f.click("core.chrome.notices", "")
	f.settle()
	if !f.tester.HasText("알림이 없다") {
		t.Fatalf("the empty center shows no 알림이 없다; the texts are %q", f.tester.Texts())
	}
}

// An entry has a side column whose close control is labelled with the title of the entry, except a progress entry.
func TestAnEntryHasASideCloseControlLabelledWithItsTitle(t *testing.T) {
	f := layoutShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	if err := f.finish("core.notices.add", map[string]any{"card": f.tabbedCards()[0], "kind": "info", "title": "Side"}); err != nil {
		t.Fatal(err)
	}
	f.click("core.chrome.notices", "")
	f.settle()
	if !f.tester.HasText("Side 지우기") {
		t.Fatalf("the entry has no close control labelled Side 지우기 in its side column; the texts are %q", f.tester.Texts())
	}
}

// The filters of the open center are radios, and the switch Quiet is a switch that stands at the right end of the filter row, aligned
// with the close control of the head (docs/spec/notifications.md#notice-center).
func TestTheCenterFiltersAreRadiosAndQuietIsASwitchAtTheRightEnd(t *testing.T) {
	f := layoutShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	f.click("core.chrome.notices", "")
	f.settle()
	tree := f.elementTree()
	for _, filter := range []string{"all", "problems", "progress"} {
		node, ok := keyed(tree, "core.notices.filter", "filter:"+filter)
		if !ok {
			t.Fatalf("no filter %s in the center", filter)
		}
		if node.Role != ui.RoleRadio {
			t.Errorf("filter %s has role %v, not a radio", filter, node.Role)
		}
	}
	quiet, ok := keyed(tree, "core.notices.quiet", "")
	if !ok {
		t.Fatal("no quiet switch in the center")
	}
	if quiet.Role != ui.RoleSwitch {
		t.Errorf("the quiet control has role %v, not a switch", quiet.Role)
	}
	toggle, ok := keyed(tree, "core.notices.toggle", "")
	if !ok {
		t.Fatal("no close control in the head")
	}
	// The head pads its right edge by notice-head-pad-right and the filter row by notice-bar-pad-right, the edge metrics that the spec
	// gives noticeHead and noticeBar (docs/spec/components/notice.json), so the switch ends their difference left of the close control.
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	head, okHead := declared.Metric("notice-head-pad-right")
	bar, okBar := declared.Metric("notice-bar-pad-right")
	if !okHead || !okBar {
		t.Fatal("the chrome metrics notice-head-pad-right and notice-bar-pad-right are not declared")
	}
	if right, want := quiet.Bounds.X+quiet.Bounds.W, toggle.Bounds.X+toggle.Bounds.W-float32(bar-head); math.Abs(float64(right-want)) > 0.5 {
		t.Errorf("the quiet switch ends at x %v, not at the right end of the row at %v", right, want)
	}
}

// The switch Quiet is the shared Toggle of the component set (.set-toggle: set-toggle-w by set-toggle-h, the track in edge while off)
// after its label, the quiet-switch text piece noticeQuietLabel in fg2 at the caption size (docs/spec/notifications.md#notice-center, F2011-5).
func TestTheQuietSwitchIsTheSharedToggleAfterItsLabel(t *testing.T) {
	f := layoutShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	f.click("core.chrome.notices", "")
	f.settle()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	metric := func(name string) float32 {
		value, ok := declared.Metric(name)
		if !ok {
			t.Fatalf("the chrome metric %s is not declared", name)
		}
		return float32(value)
	}
	tree := f.elementTree()
	quiet, ok := keyed(tree, "core.notices.quiet", "")
	if !ok {
		t.Fatal("no quiet switch in the center")
	}
	b := quiet.Bounds
	if w, h := metric("set-toggle-w"), metric("set-toggle-h"); math.Abs(float64(b.W-w)) > 0.01 || math.Abs(float64(b.H-h)) > 0.01 {
		t.Errorf("the quiet switch is %v by %v, the Toggle is %v by %v", b.W, b.H, w, h)
	}
	palette := f.palette()
	// The setting quietToasts is off, so the end of the track, where the knob is not, shows edge.
	if p := f.pixelOf(b.X+b.W-metric("set-knob-inset")-1, b.Y+b.H/2); !sameAs(p, palette.Edge) {
		t.Errorf("the track of the quiet switch draws %v at its end while off, the Toggle draws edge %v", p, palette.Edge)
	}
	panel, ok := exposedNode(tree, "core.notices.panel", "")
	if !ok {
		t.Fatal("the notice center is not open")
	}
	var label ui.ElementNode
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			walk(node.Children)
			if node.Text == "조용히" && node.Role != ui.RoleSwitch && len(node.Children) == 0 {
				label = node
			}
		}
	}
	walk(panel.Children)
	if label.Text == "" {
		t.Errorf("the center shows no label 조용히 apart from the switch, which the page draws before the Toggle")
		return
	}
	size := float32(status[map[string]any](t, f.shellFixture, "core.settings")["values"].(map[string]any)["size"].(float64))
	if caption := size * metric("text-caption-at-base") / metric("text-base"); math.Abs(float64(label.FontSize-caption)) > 0.01 {
		t.Errorf("the label 조용히 is %v points, the page draws the caption size %v", label.FontSize, caption)
	}
	if label.Bounds.X+label.Bounds.W > b.X {
		t.Errorf("the label 조용히 ends at x %v, after the start of the switch at %v", label.Bounds.X+label.Bounds.W, b.X)
	}
	if countNear(f.shellFixture, label, palette.Fg2) == 0 {
		t.Errorf("the label 조용히 draws no pixel of fg2 %v", palette.Fg2)
	}
}
