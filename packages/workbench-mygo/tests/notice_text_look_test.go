package workbench_test

import (
	"regexp"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// panelText returns the node of the open notice center that shows text.
func panelText(t *testing.T, f *tabShell, text string) ui.ElementNode {
	t.Helper()
	panel, ok := exposedNode(f.tester.ElementTree(), "core.notices.panel", "")
	if !ok {
		t.Fatal("the notice center is not open")
	}
	node, ok := nodeWithTextAt(panel.Children, text)
	if !ok {
		t.Fatalf("the notice center shows no text %q; the texts are %q", text, f.tester.Texts())
	}
	return node
}

// panelTextMatching returns the node of the open notice center whose text matches pattern.
func panelTextMatching(t *testing.T, f *tabShell, pattern *regexp.Regexp) ui.ElementNode {
	t.Helper()
	panel, ok := exposedNode(f.tester.ElementTree(), "core.notices.panel", "")
	if !ok {
		t.Fatal("the notice center is not open")
	}
	var found func([]ui.ElementNode) (ui.ElementNode, bool)
	found = func(nodes []ui.ElementNode) (ui.ElementNode, bool) {
		for _, node := range nodes {
			if pattern.MatchString(node.Text) {
				return node, true
			}
			if got, ok := found(node.Children); ok {
				return got, true
			}
		}
		return ui.ElementNode{}, false
	}
	node, ok := found(panel.Children)
	if !ok {
		t.Fatalf("the notice center shows no text matching %s; the texts are %q", pattern, f.tester.Texts())
	}
	return node
}

// The texts of the open notice center draw the sizes, weights and colors of the page (packages/workbench/app.css): the title of the
// head at notice-title-size and weight 650 (.notice-center__head strong), a group label in fg3 at the caption size and weight 650
// (.notice-center__label), the title of an entry at the small size and weight 600 (.notice-center__title), its text in fg2 at the small
// size (.notice-center__text), its time in fg3 at notice-src-size (.notice-center__side time) and the rule of the foot at the caption
// size (.notice-center__foot); the center itself sets the caption size (.notice-center).
func TestTheNoticeCenterTextsDrawTheLookOfThePage(t *testing.T) {
	f := layoutShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	if err := f.finish("core.notices.add", map[string]any{"card": f.tabbedCards()[0], "kind": "info", "title": "Shown", "text": "Body of the notice"}); err != nil {
		t.Fatal(err)
	}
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
	size := float32(status[map[string]any](t, f.shellFixture, "core.settings")["values"].(map[string]any)["size"].(float64))
	atSize := func(name string) float32 { return size * metric(name) / metric("text-base") }
	palette := f.palette()
	cases := []struct {
		what   string
		node   ui.ElementNode
		size   float32
		weight int
		color  *ui.Color
	}{
		{"the title of the head", panelText(t, f, "알림"), metric("notice-title-size"), 650, nil},
		{"the group label", panelText(t, f, "오늘"), atSize("text-caption-at-base"), 650, &palette.Fg3},
		{"the title of the entry", panelText(t, f, "Shown"), atSize("text-small-at-base"), 600, nil},
		{"the text of the entry", panelText(t, f, "Body of the notice"), atSize("text-small-at-base"), 0, &palette.Fg2},
		{"the time of the entry", panelTextMatching(t, f, regexp.MustCompile(`^\d\d:\d\d$`)), metric("notice-src-size"), 0, &palette.Fg3},
		{"the rule of the foot", panelText(t, f, "오류는 지울 때까지, 나머지는 7일 동안 남는다"), atSize("text-caption-at-base"), 0, nil},
	}
	for _, c := range cases {
		if c.node.FontSize != c.size {
			t.Errorf("%s is %v points, the page draws %v", c.what, c.node.FontSize, c.size)
		}
		if c.weight != 0 && c.node.FontWeight != c.weight {
			t.Errorf("%s has weight %d, the page draws %d", c.what, c.node.FontWeight, c.weight)
		}
		if c.color != nil && countNear(f.shellFixture, c.node, *c.color) == 0 {
			t.Errorf("%s draws no pixel of %v", c.what, *c.color)
		}
	}
}
