package workbench_test

import (
	"bytes"
	"encoding/json"
	"image/color"
	"os"
	"path/filepath"
	"testing"

	"github.com/egoist/mygo/ui"
)

// The shared cases of the look preview (docs/spec/cases/settings-look-preview.json, docs/spec/settings.md#look): the look page draws the
// name of each card of a case and the text of each span of its lines (docs/design/settings-projects-plugins.html, miniPreview).
// contract: settings.look.preview-draws-the-sample-cards
func TestTheLookPreviewDrawsTheSampleLinesOfTheDesign(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "settings-look-preview.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Description string `json:"description"`
		Cases       []struct {
			Name  string `json:"name"`
			Cards []struct {
				Head  string        `json:"head"`
				Lines [][][2]string `json:"lines"`
			} `json:"cards"`
		} `json:"cases"`
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("settings-look-preview.json: %v", err)
	}
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	f.settle()
	for _, c := range file.Cases {
		for _, card := range c.Cards {
			texts := []string{card.Head}
			for _, line := range card.Lines {
				for _, span := range line {
					texts = append(texts, span[0])
				}
			}
			for _, line := range texts {
				if !f.tester.HasText(line) {
					t.Fatalf("%s: the look preview has no text %q; the texts are %q", c.Name, line, f.tester.Texts())
				}
			}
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
