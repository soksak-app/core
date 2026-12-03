package workbench_test

import (
	"image/color"
	"math"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// setName returns the drawn name of the set id: the text leaf of its card that holds the name, which the card reports as its label.
func setName(f *shellFixture, id string) ui.ElementNode {
	f.t.Helper()
	card := exposedNodeOf(f, "core.settings-tab.set-card", id)
	name, ok := nodeLabeled(card.Children, card.Label)
	if !ok {
		f.t.Fatalf("the card of %s holds no text %q", id, card.Label)
	}
	return name
}

// TestASetRowIsDrawnAsACardWithItsActionsInASecondColumn checks the set row of Sidebar sets as the card of the design's .set-row: the
// name starts inside the card at the padding of 12 points after the border of 1 point, and the button core.settings-tab.delete ends inside the card at the same
// padding, so the actions stand in a second column of the row (docs/spec/settings.md#sidebar-sets).
func TestASetRowIsDrawnAsACardWithItsActionsInASecondColumn(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.click("core.settings-tab.create", "")
	card := exposedNodeOf(f, "core.settings-tab.set-card", "set-2")
	title := setName(f, "set-2")
	remove := exposedNodeOf(f, "core.settings-tab.delete", "delete:set-2")
	const inset = 13 // the border of 1 point and the padding of 12 points
	if title.Bounds.X != card.Bounds.X+inset {
		t.Fatalf("the name starts at x %v, want the card start %v plus %v", title.Bounds.X, card.Bounds.X, inset)
	}
	if end := remove.Bounds.X + remove.Bounds.W; end != card.Bounds.X+card.Bounds.W-inset {
		t.Fatalf("the button 삭제 ends at x %v, want the card end %v less %v", end, card.Bounds.X+card.Bounds.W, inset)
	}
	if remove.Bounds.X <= title.Bounds.X {
		t.Fatalf("the button 삭제 does not stand in a second column: x %v after the name at x %v", remove.Bounds.X, title.Bounds.X)
	}
}

// TestASetCardHasTheLookOfTheDesign checks the set card as the .set-row of the design: on the background with the rule border, and with
// the rail border while the set is edited (docs/spec/settings.md#sidebar-sets).
func TestASetCardHasTheLookOfTheDesign(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.click("core.settings-tab.create", "")
	palette := f.palette()
	opaque := func(c ui.Color) color.RGBA { return color.RGBA{c.R, c.G, c.B, 255} }
	bw := palette.BorderWidth
	var plain, edited int
	for _, node := range exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.set-card") {
		box := node.Bounds
		border, fill := f.pixelOf(box.X+box.W/2, box.Y+bw/2), f.pixelOf(box.X+box.W/2, box.Y+bw+1)
		if fill != opaque(palette.Bg) {
			t.Errorf("the set card %s is filled with %v, not the background %v", node.Label, fill, opaque(palette.Bg))
		}
		switch border {
		case opaque(palette.Rule):
			plain++
		case opaque(palette.Rail):
			edited++
		default:
			t.Errorf("the border of the set card %s is %v, neither the rule %v nor the rail %v", node.Label, border, opaque(palette.Rule), opaque(palette.Rail))
		}
	}
	if edited != 1 || plain == 0 {
		t.Fatalf("%d set cards have the rail border and %d the rule border, want the edited set alone with the rail", edited, plain)
	}
}

// TestASetCardHasItsHeadOnOneLineAndChipsWithoutRemoval checks the body of a set card as settings-sets.js draws it: the head line holds the
// name and the neutral layout badge side by side, the chips of the list have no ×, which only the editor has, and the confirmation of a
// removal stands in the actions column in place of core.settings-tab.edit and core.settings-tab.delete (docs/spec/settings.md#sidebar-sets).
func TestASetCardHasItsHeadOnOneLineAndChipsWithoutRemoval(t *testing.T) {
	f := settingsMetricsPage(t, "sets")
	name, badge := textLeaf(f, "하나").Bounds, textLeaf(f, "목록").Bounds
	if badge.X < name.X+name.W || badge.Y > name.Y+name.H || badge.Y+badge.H < name.Y {
		t.Errorf("the layout badge %+v does not follow the name %+v on its line", badge, name)
	}
	if len(f.controlsNamed("core.settings-tab.value-chip")) == 0 {
		t.Fatal("the set list shows no section chip")
	}
	if removals := f.controlsNamed("core.settings-tab.row-act"); len(removals) != 0 {
		t.Errorf("the chips of the set list have %d removal controls", len(removals))
	}
	card := exposedNodeOf(f, "core.settings-tab.set-card", "set-1").Bounds
	f.click("core.settings-tab.delete", "delete:set-1")
	if f.has("core.settings-tab.edit", "edit:set-1") {
		t.Error("the confirmation keeps the button 편집")
	}
	ask := textLeaf(f, "삭제할까?").Bounds
	no := exposedNodeOf(f, "core.settings-tab.confirm-no", "confirm-no:set-1").Bounds
	if ask.X < card.X+card.W/2 || ask.X+ask.W > no.X {
		t.Errorf("the question %+v does not stand in the actions column before 취소 %+v of the card %+v", ask, no, card)
	}
}

// TestASetCardSpacesItsLinesAsTheDesign checks the spacing of the body of a set card as the .set-row of the design: the head holds the name
// and the layout badge set-card-name-gap apart (.set-n), and the line of the chips starts set-card-line-gap under the head (.set-meta)
// (docs/spec/settings.md#sidebar-sets).
func TestASetCardSpacesItsLinesAsTheDesign(t *testing.T) {
	f := settingsMetricsPage(t, "sets")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	metric := func(name string) float32 {
		value, ok := declared.Metric(name)
		if !ok {
			t.Fatalf("no chrome metric %s", name)
		}
		return float32(value)
	}
	// The name and the layout badge are the weight 600 texts; the chip of the same text has weight 400 (.set-n and .sl-n of the design).
	nameNode, ok := setCardNameAt(f.tester.ElementTree(), "하나")
	if !ok {
		t.Fatal("the set card holds no name 하나")
	}
	badgeNode, ok := setCardNameAt(f.tester.ElementTree(), "목록")
	if !ok {
		t.Fatal("the set card holds no layout badge 목록")
	}
	name, badge := nameNode.Bounds, badgeNode.Bounds
	chips := exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.value-chip")
	if len(chips) == 0 {
		t.Fatal("the set list shows no section chip")
	}
	// The badge is a .c-badge of the design, which has set-badge-pad at each side of its text; the box starts set-card-name-gap after the name.
	badgeBox := badge.X - metric("set-badge-pad")
	if gap, want := badgeBox-(name.X+name.W), metric("set-card-name-gap"); math.Abs(float64(gap-want)) > 0.5 {
		t.Errorf("the layout badge box starts %v after the name, not set-card-name-gap %v", gap, want)
	}
	// The head ends at the lower edge of its boxes: the name box and the badge box of 20 points (.set-n holds the badge as a box).
	// The chips of the first set of the fixture are the first chips under its head.
	badgeFrame, _, ok := badgeBoxOf(f.tester.ElementTree(), "목록")
	if !ok {
		t.Fatal("the set card holds no layout badge box 목록")
	}
	bottom := max(name.Y+name.H, badgeFrame.Bounds.Y+badgeFrame.Bounds.H)
	first := float32(math.Inf(1))
	for _, chip := range chips {
		if chip.Bounds.Y > name.Y {
			first = min(first, chip.Bounds.Y)
		}
	}
	if gap, want := first-bottom, metric("set-card-line-gap"); math.Abs(float64(gap-want)) > 0.5 {
		t.Errorf("the chips start %v under the head, not set-card-line-gap %v", gap, want)
	}
}

// TestTheTextOfASetCardIsAsHighAsItsLineHeight checks the box of the name of a set as the line box of its text style: the control text size
// of the settings tab, as high as the declared line height of that size (the caption is checked by its own test)
// (docs/spec/settings.md#layout-values).
func TestTheTextOfASetCardIsAsHighAsItsLineHeight(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.click("core.settings-tab.create", "")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	base, _ := declared.Metric("text-base")
	leading, _ := declared.Metric("line-height")
	values := status[map[string]any](t, f, "core.settings")["values"].(map[string]any)
	fontSize := func(name string) float32 {
		at, _ := declared.Metric(name)
		return float32(values["size"].(float64) * at / base)
	}
	lineOf := func(size float32) float32 { return float32(math.Floor(float64(size)*leading + 1e-3)) }
	name := setName(f, "set-2")
	if want := lineOf(fontSize("set-text")); name.Bounds.H != want {
		t.Errorf("the name of the set is %v high, its line height at the text size of the tab is %v", name.Bounds.H, want)
	}
}

// TestTheNameOfASetCardIsTheSemiboldControlTextOfTheDesign checks the name of a set as the .set-n of the design: weight 600 at the text size of
// the settings tab, 12.5 points, which the width of the name shows (design docs/design/settings-projects-plugins.html line 289, docs/spec/settings.md#sidebar-sets).
func TestTheNameOfASetCardIsTheSemiboldControlTextOfTheDesign(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.click("core.settings-tab.create", "")
	name := setName(f, "set-2")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	base, _ := declared.Metric("text-base")
	leading, _ := declared.Metric("line-height")
	// The .set-n of the design has no size of its own: it inherits the 12.5 points of the tab (.set-root), the set-text token.
	at, _ := declared.Metric("set-text")
	values := status[map[string]any](t, f, "core.settings")["values"].(map[string]any)
	size := float32(values["size"].(float64) * at / base)
	layout := ui.ShapeRichTextWith([]ui.Span{{Text: name.Label, Size: size, Weight: 600}}, ui.Font{Size: size, Weight: 600, LineHeight: float32(leading)},
		ui.TextShape{Width: 1000, KeepAll: true})
	if want := layout.Lines()[0].Rect.W; math.Abs(float64(name.Bounds.W-want)) > 1 {
		t.Errorf("the name %q is %v wide, the semibold control text of the design is %v wide", name.Label, name.Bounds.W, want)
	}
}

// TestTheCaptionOfAnEmptySetIsTheHelpTextOfTheDesign checks the caption of a set without sections as the .c-desc of the design: the help text size
// set-text-help at weight 400, one line of that size high (design docs/design/settings-projects-plugins.html line 267, docs/spec/settings.md#sidebar-sets).
func TestTheCaptionOfAnEmptySetIsTheHelpTextOfTheDesign(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.click("core.settings-tab.create", "")
	caption, ok := groupLabeled(f.tester.ElementTree(), "섹션 없음")
	if !ok {
		t.Fatalf("the empty set shows no caption 섹션 없음; the texts are %q", f.tester.Texts())
	}
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	help, _ := declared.Metric("set-text-help")
	leading, _ := declared.Metric("line-height")
	size := float32(help)
	line := float32(math.Floor(float64(size)*leading + 1e-3))
	if caption.Bounds.H != line {
		t.Errorf("the caption 섹션 없음 is %v high, its line at the help text size %v is %v", caption.Bounds.H, size, line)
	}
}
