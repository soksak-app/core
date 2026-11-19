package workbench_test

import (
	"image/color"
	"math"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

type partyDrawnRead struct {
	ID          string         `json:"id"`
	Color       string         `json:"color"`
	LeaderColor *string        `json:"leaderColor"`
	Outline     [][][2]float64 `json:"outline"`
}

// TestAPartyDrawsItsOutlineInItsColorAndTheLeaderBorder checks the drawing of docs/spec/parties.md#drawing in the frame: the outer
// outline of a party of two touching cards is drawn in the party color, and the part of it on the border of the leader card is drawn
// in the leader color, which follows party-leader of the theme while the party has no leader color. The frame is read as its pixels at
// the outline that core.parties reports, which the plane origin, the top left corner of the left card, places in the window.
func TestAPartyDrawsItsOutlineInItsColorAndTheLeaderBorder(t *testing.T) {
	f, left, right := splitShell(t)
	f.settle()
	f.run("core.party.create", map[string]any{"cards": []string{left, right}, "leader": left})
	f.settle()
	parties := status[[]partyDrawnRead](t, f, "core.parties")
	if len(parties) != 1 || len(parties[0].Outline) != 1 || parties[0].LeaderColor != nil {
		t.Fatalf("core.parties is %+v", parties)
	}
	declared, err := workbench.ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	leaderColor, err := declared.PartyColor("midnight", "dark", "party-leader")
	if err != nil {
		t.Fatal(err)
	}
	leftBox, rightBox := f.box("core.card", left), f.box("core.card", right)
	// The left card is the first card of the plane, so its plane rectangle starts at the plane origin.
	originY := leftBox.Y
	top := math.Inf(1)
	for _, point := range parties[0].Outline[0] {
		top = math.Min(top, point[1])
	}
	y := originY + float32(top)
	if got, want := f.pixelOf(rightBox.X+rightBox.W/2, y), opaque(ui.Hex(parties[0].Color)); !near(got, want) {
		t.Fatalf("the party outline above the right card is %v, want the party color %v", got, want)
	}
	if got, want := f.pixelOf(leftBox.X+leftBox.W/2, y), opaque(ui.Hex(leaderColor)); !near(got, want) {
		t.Fatalf("the party outline above the leader card is %v, want the leader color %v", got, want)
	}
}

// topOf returns the least y of the points of the first loop of a party outline.
func topOf(outline [][][2]float64) float64 {
	top := math.Inf(1)
	for _, point := range outline[0] {
		top = math.Min(top, point[1])
	}
	return top
}

// TestAPartyTakesTheColorsOfTheShownThemeAndMode checks the colors of docs/spec/parties.md#identity-and-values in another mode and
// another theme than the first theme in dark mode: a new party takes party-1 of the shown theme and mode, its leader sides follow
// party-leader of the shown theme and mode, and a change of the theme draws the leader sides of a party in the new party-leader at once,
// while the party keeps its stored color.
// contract: workbench.parties.drawing
func TestAPartyTakesTheColorsOfTheShownThemeAndMode(t *testing.T) {
	f, left, right := splitShell(t)
	catalog, err := workbench.ReadSettingsCatalog()
	if err != nil {
		t.Fatal(err)
	}
	colorsOf := func(name, mode string) map[string]string {
		theme, err := catalog.Theme(name)
		if err != nil {
			t.Fatal(err)
		}
		if mode == "light" {
			return theme.Light
		}
		return theme.Dark
	}
	leaderPixel := func() color.RGBA {
		parties := status[[]partyDrawnRead](t, f, "core.parties")
		leftBox := f.box("core.card", left)
		return f.pixelOf(leftBox.X+leftBox.W/2, leftBox.Y+float32(topOf(parties[0].Outline)))
	}
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "light"})
	f.settle()
	f.run("core.party.create", map[string]any{"cards": []string{left, right}, "leader": left})
	f.settle()
	light := colorsOf("midnight", "light")
	if got := status[[]partyDrawnRead](t, f, "core.parties")[0].Color; got != light["party-1"] {
		t.Fatalf("a new party in midnight light has the color %s, want party-1 of midnight light %s", got, light["party-1"])
	}
	if got, want := leaderPixel(), opaque(ui.Hex(light["party-leader"])); !near(got, want) {
		t.Fatalf("the leader sides in midnight light are %v, want party-leader of midnight light %v", got, want)
	}
	f.run("core.settings.theme", map[string]any{"name": "nord", "mode": "dark"})
	f.settle()
	nord := colorsOf("nord", "dark")
	if got := status[[]partyDrawnRead](t, f, "core.parties")[0].Color; got != light["party-1"] {
		t.Fatalf("the party changed its stored color to %s on a change of the theme, want %s", got, light["party-1"])
	}
	if got, want := leaderPixel(), opaque(ui.Hex(nord["party-leader"])); !near(got, want) {
		t.Fatalf("the leader sides after the change to nord dark are %v, want party-leader of nord dark %v", got, want)
	}
	f.run("core.party.delete", map[string]any{"party": "p1"})
	f.run("core.party.create", map[string]any{"cards": []string{left, right}})
	f.settle()
	if got := status[[]partyDrawnRead](t, f, "core.parties")[0].Color; got != nord["party-1"] {
		t.Fatalf("a new party in nord dark has the color %s, want party-1 of nord dark %s", got, nord["party-1"])
	}
}
