package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"
)

// The path row of the home, which opens a path typed in the search field, labels the path with the colon of the design and is inset
// by the empty padding of the design: 14 points at the sides, inside the 1-point border of the list, as the row draws no line of its own
// (docs/design/settings-projects-plugins.html, .ln-empty: padding 18px 14px, gap 10px, the label of the path row; homeEntry of
// docs/spec/components/home.json).
func TestTheHomePathRowLabelIsInsetAndHasTheColon(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	f.run("core.home.search", map[string]string{"query": "/work/none"})
	f.settle()
	list, ok := findNode(f.tester.ElementTree(), func(n ui.ElementNode) bool { return n.Label == "프로젝트" && n.Role == ui.RoleListBox })
	if !ok {
		t.Fatal("the home draws no project list")
	}
	label, ok := f.tester.Find("이 경로를 프로젝트로 연다:")
	if !ok {
		t.Fatalf("the path row shows no label with the colon; the texts are %q", f.tester.Texts())
	}
	if dx := label.X - list.Bounds.X; math.Abs(float64(dx)-15) > 0.5 {
		t.Fatalf("the label starts %v inside the project list, want 15 (the border of the list 1 and padding 14)", dx)
	}
}
