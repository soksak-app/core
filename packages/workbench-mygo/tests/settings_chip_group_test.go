package workbench_test

import (
	"image/color"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The settings chip and its close control stand in one group while the settings tab is in front: the group has the surface token bg4
// behind the chip and the border token line2 right of the close control (docs/spec/settings.md#theme, the design group .tgroup.on).
func TestTheSettingsChipGroupHasItsSurfaceAndBorderWhileTheTabIsInFront(t *testing.T) {
	f, _, _ := twoProjects(t)
	f.run("core.settings.open", nil)
	f.settle()
	chip := element(t, f.tester, "core.settings-tab.chip", "")
	closing := element(t, f.tester, "core.settings-tab.close", "")
	palette := f.palette()
	surface := color.RGBA{palette.Bg4.R, palette.Bg4.G, palette.Bg4.B, 255}
	border := color.RGBA{palette.Line2.R, palette.Line2.G, palette.Line2.B, 255}
	mid := chip.Bounds.Y + chip.Bounds.H/2
	// The point 2 px inside the chip's left edge lies in the group, behind the label, where the surface stands.
	if got := f.pixelOf(chip.Bounds.X+2, mid); got != surface {
		t.Fatalf("the group behind the settings chip is %v, want the surface token %v", got, surface)
	}
	// The group border stands within 6 px right of the close control.
	right := closing.Bounds.X + closing.Bounds.W
	found := false
	for x := right; x < right+6; x++ {
		if f.pixelOf(x, mid) == border {
			found = true
		}
	}
	if !found {
		t.Fatalf("no border token %v right of the close control %+v", border, closing.Bounds)
	}
}

// The close control of the settings chip is the design .tchip-x: a square of title-bar-chip-x that stands right after the chip with no gap
// and title-bar-chip-x-end before the end of the group, and draws the icon settings-close, not a text glyph (docs/design/settings-projects-plugins.html).
func TestTheSettingsChipCloseIsTheDesignSquareRightAfterTheChip(t *testing.T) {
	f, _, _ := twoProjects(t)
	f.run("core.settings.open", nil)
	f.settle()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	side := float32(declared.ChromeNumber("title-bar-chip-x", "px"))
	chip := element(t, f.tester, "core.settings-tab.chip", "").Bounds
	closing := element(t, f.tester, "core.settings-tab.close", "")
	if closing.Bounds.W != side || closing.Bounds.H != side {
		t.Errorf("the close control is %vx%v, want the square %v", closing.Bounds.W, closing.Bounds.H, side)
	}
	if gap := closing.Bounds.X - (chip.X + chip.W); gap != 0 {
		t.Errorf("the close control stands %v after the chip, want 0", gap)
	}
	if drawsLabel(closing.Children, "×") {
		t.Error("the close control draws the text ×, want the icon settings-close")
	}
}

// The chip keeps the transparent border bw of .settings-chip__open while the tab is in front, as behind another screen, so its width does
// not change when it comes to the front (docs/spec/settings.md#opening-and-closing).
func TestTheSettingsChipKeepsItsWidthInFront(t *testing.T) {
	f, alpha, _ := twoProjects(t)
	f.run("core.settings.open", nil)
	f.settle()
	front := element(t, f.tester, "core.settings-tab.chip", "").Bounds
	f.run("core.project.activate", map[string]any{"id": alpha})
	f.settle()
	behind := element(t, f.tester, "core.settings-tab.chip", "").Bounds
	if front.W != behind.W {
		t.Fatalf("the settings chip is %v wide in front and %v behind, want one width", front.W, behind.W)
	}
}

// The group of the chip in front is as high as the chip and its border, as the page draws .settings-chip[data-on=true] around its chip,
// so the chip stands at the same height in front and behind.
func TestTheSettingsChipStandsAtOneHeightInFrontAndBehind(t *testing.T) {
	f, alpha, _ := twoProjects(t)
	f.run("core.settings.open", nil)
	f.settle()
	front := element(t, f.tester, "core.settings-tab.chip", "").Bounds
	f.run("core.project.activate", map[string]any{"id": alpha})
	f.settle()
	behind := element(t, f.tester, "core.settings-tab.chip", "").Bounds
	if front.Y != behind.Y {
		t.Fatalf("the settings chip stands at y %v in front and %v behind, want one height", front.Y, behind.Y)
	}
}
