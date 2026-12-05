package workbench_test

import (
	"image/color"
	"testing"

	"github.com/egoist/mygo/ui"
)

// blankSetName opens the editor of a new set on the sets page and empties its name field, which shows the help error
// (docs/spec/settings.md#controls).
func blankSetName(t *testing.T) *shellFixture {
	t.Helper()
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.click("core.settings-tab.create", "")
	f.run("core.focus.set", map[string]any{"name": "core.settings-tab.set-title", "index": 0})
	f.settle()
	// The name of the new set is four characters; the backspace keys empty the field.
	for range 4 {
		f.tester.Key(0, ui.KeyBackspace)
		f.settle()
	}
	return f
}

// nodeHasColor reports whether a device pixel inside the bounds of node has the color want.
func (f *shellFixture) nodeHasColor(node ui.ElementNode, want color.RGBA) bool {
	f.t.Helper()
	image := f.tester.Image()
	scale := float32(image.Bounds().Dx()) / f.tester.ElementTree()[0].Bounds.W
	box := node.Bounds
	for y := int(box.Y * scale); y < int((box.Y+box.H)*scale); y++ {
		for x := int(box.X * scale); x < int((box.X+box.W)*scale); x++ {
			if image.RGBAAt(x, y) == want {
				return true
			}
		}
	}
	return false
}

// The help error under an empty name is drawn in the error token of the palette, as the design draws .set-help--err
// (docs/design/settings-projects-plugins.html, docs/spec/settings.md#controls).
func TestTheBlankSetNameHelpErrorIsDrawnInTheErrorToken(t *testing.T) {
	f := blankSetName(t)
	lines := exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.text-error")
	if len(lines) != 1 {
		t.Fatalf("the empty name has %d core.settings-tab.text-error elements, want 1; the texts are %q", len(lines), f.tester.Texts())
	}
	want := f.palette().No
	f.tester.SetScale(tokenScale)
	if !f.nodeHasColor(lines[0], color.RGBA{want.R, want.G, want.B, 255}) {
		t.Fatalf("the help error %v has no pixel of the error token %v", lines[0].Bounds, want)
	}
}

// The border of an invalid field is the error token of the palette, as the design draws .set-input--invalid
// (docs/design/settings-projects-plugins.html, docs/spec/settings.md#controls).
func TestTheInvalidSetNameBorderIsDrawnInTheErrorToken(t *testing.T) {
	f := blankSetName(t)
	lines := exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.text-error")
	if len(lines) != 1 {
		t.Fatalf("the empty name has %d core.settings-tab.text-error elements, want 1; the texts are %q", len(lines), f.tester.Texts())
	}
	// The field of the name is the set-title element that ends above its help line and is nearest to it.
	var field *ui.ElementNode
	for _, node := range exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.set-title") {
		end := node.Bounds.Y + node.Bounds.H
		if end > lines[0].Bounds.Y {
			continue
		}
		if field == nil || end > field.Bounds.Y+field.Bounds.H {
			n := node
			field = &n
		}
	}
	if field == nil {
		t.Fatalf("no set-title field ends above the help line %v", lines[0].Bounds)
	}
	box := field.Bounds
	want := f.palette().No
	target := color.RGBA{want.R, want.G, want.B, 255}
	// The left edge of the field is its border; the middle band is clear of the corners.
	for y := box.Y + box.H*0.25; y < box.Y+box.H*0.75; y++ {
		if f.pixelOf(box.X, y) == target || f.pixelOf(box.X+1, y) == target {
			return
		}
	}
	t.Fatalf("the invalid field %v has no border pixel of the error token %v", box, want)
}
