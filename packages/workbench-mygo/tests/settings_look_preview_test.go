package workbench_test

import (
	"image/color"
	"testing"

	"github.com/egoist/mygo/ui"
)

// The look preview draws each sample line of its two cards with the text of the design: the terminal card shows its command line and its
// count line, the browser card its address and its status line (docs/design/settings-projects-plugins.html, miniPreview; docs/spec/settings.md#pages).
func TestTheLookPreviewDrawsTheSampleLinesOfTheDesign(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	f.settle()
	for _, line := range []string{"~/project1", " $ sok status", "●", " 3 cards · 2 agents", "localhost:5173", "200", " GET /settings"} {
		if !f.tester.HasText(line) {
			t.Fatalf("the look preview has no sample line %q; the texts are %q", line, f.tester.Texts())
		}
	}
}

// labelNode returns the first element of the tree whose label is the given text, or nil.
func labelNode(nodes []ui.ElementNode, label string) *ui.ElementNode {
	for i := range nodes {
		if nodes[i].Label == label {
			return &nodes[i]
		}
		if found := labelNode(nodes[i].Children, label); found != nil {
			return found
		}
	}
	return nil
}

// The name of the terminal line is the design's bold span, the dot is its accent span and the rest of the line is the body color
// (docs/design/settings-projects-plugins.html, .card-b b and .card-b em; docs/spec/settings.md#pages).
func TestTheLookPreviewDrawsTheNameAndTheDotAsTheDesignSpans(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	f.settle()
	palette := f.palette()
	name := labelNode(f.tester.ElementTree(), "~/project1")
	if name == nil {
		t.Fatalf("the look preview has no span %q; the texts are %q", "~/project1", f.tester.Texts())
	}
	if name.FontWeight != 600 {
		t.Fatalf("the name span has the weight %d, want 600", name.FontWeight)
	}
	if want := palette.Fg; !f.nodeHasColor(*name, color.RGBA{want.R, want.G, want.B, 255}) {
		t.Fatalf("the name span has no pixel of the fg token %v", want)
	}
	dot := labelNode(f.tester.ElementTree(), "●")
	if dot == nil {
		t.Fatalf("the look preview has no dot span; the texts are %q", f.tester.Texts())
	}
	if want := palette.Rail; !f.nodeHasColor(*dot, color.RGBA{want.R, want.G, want.B, 255}) {
		t.Fatalf("the dot span has no pixel of the accent token %v", want)
	}
	rest := labelNode(f.tester.ElementTree(), " $ sok status")
	if rest == nil {
		t.Fatalf("the look preview has no body text after the name; the texts are %q", f.tester.Texts())
	}
	if want := palette.Fg2; !f.nodeHasColor(*rest, color.RGBA{want.R, want.G, want.B, 255}) {
		t.Fatalf("the body text has no pixel of the fg2 token %v", want)
	}
}
