package workbench_test

import (
	"image/color"
	"math"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The project home draws the values of the design launcher (docs/design/settings-projects-plugins.html, renderLauncher and the .ln rules): the column on
// bg1, the list border and the row lines in rule, the selected row in acc-soft, the notes in fg2, the soksak logo in the brand text
// colour, and the open badge as the Badge of the acc tone. Each value is read from the pixels of the window, which the palette of the theme gives.

// findNode returns the first node of the tree that the match accepts, searching the children of every node.
func findNode(nodes []ui.ElementNode, match func(ui.ElementNode) bool) (ui.ElementNode, bool) {
	for _, node := range nodes {
		if match(node) {
			return node, true
		}
		if found, ok := findNode(node.Children, match); ok {
			return found, true
		}
	}
	return ui.ElementNode{}, false
}

// lowestLabelled returns the node with the label that lies lowest in the window.
func lowestLabelled(nodes []ui.ElementNode, label string) (ui.ElementNode, bool) {
	var best ui.ElementNode
	found := false
	var walk func([]ui.ElementNode)
	walk = func(list []ui.ElementNode) {
		for _, node := range list {
			if node.Label == label && (!found || node.Bounds.Y > best.Bounds.Y) {
				best, found = node, true
			}
			walk(node.Children)
		}
	}
	walk(nodes)
	return best, found
}

// nearChannel reports whether two channels of a color differ by at most two steps.
func nearChannel(a, b uint8) bool {
	return math.Abs(float64(a)-float64(b)) <= 2
}

// sameAs reports whether a pixel has the color, channel by channel within two steps.
func sameAs(p color.RGBA, want ui.Color) bool {
	return nearChannel(p.R, want.R) && nearChannel(p.G, want.G) && nearChannel(p.B, want.B)
}

// tinted is the color of a tint with its alpha drawn over an opaque base, as the window composes them.
func tinted(base, tint ui.Color) ui.Color {
	a := float64(tint.A) / 255
	mix := func(b, t uint8) uint8 { return uint8(math.Round(float64(b)*(1-a) + float64(t)*a)) }
	return ui.Color{R: mix(base.R, tint.R), G: mix(base.G, tint.G), B: mix(base.B, tint.B), A: 255}
}

// brightest returns the pixel of a node's box with the largest sum of channels: a solid text reaches its own color there, and
// the anti-aliased edges of the glyphs are darker than the color of the text on the dark theme.
func brightest(f *shellFixture, box ui.ElementNode) color.RGBA {
	var best color.RGBA
	for y := box.Bounds.Y; y < box.Bounds.Y+box.Bounds.H; y++ {
		for x := box.Bounds.X; x < box.Bounds.X+box.Bounds.W; x++ {
			p := f.pixelOf(x, y)
			if int(p.R)+int(p.G)+int(p.B) > int(best.R)+int(best.G)+int(best.B) {
				best = p
			}
		}
	}
	return best
}

// countNear counts the pixels of a node's box that have the color, channel by channel within two steps.
func countNear(f *shellFixture, box ui.ElementNode, want ui.Color) int {
	n := 0
	for y := box.Bounds.Y; y < box.Bounds.Y+box.Bounds.H; y++ {
		for x := box.Bounds.X; x < box.Bounds.X+box.Bounds.W; x++ {
			if sameAs(f.pixelOf(x, y), want) {
				n++
			}
		}
	}
	return n
}

func TestTheProjectHomeDrawsTheLauncherValuesOfTheDesign(t *testing.T) {
	f, alpha, beta := twoProjects(t)
	f.run("core.projects.browse", nil)
	// The first project is opened, so the home shows its open badge, and then the home comes back with the project open.
	f.run("core.home.open", map[string]string{"project": alpha})
	f.run("core.projects.browse", nil)
	palette := f.palette()
	tree := f.tester.ElementTree()

	list, ok := findNode(tree, func(n ui.ElementNode) bool { return n.Label == "프로젝트" && n.Role == ui.RoleListBox })
	if !ok {
		t.Fatal("the project home has no list")
	}
	upper, ok := exposedNode(tree, "core.home.open", alpha)
	if !ok {
		t.Fatalf("no row of %s", alpha)
	}
	upperRow, ok := parentOf(tree, upper.ID)
	if !ok {
		t.Fatalf("the open button of %s has no row", alpha)
	}
	lower, ok := exposedNode(tree, "core.home.open", beta)
	if !ok {
		t.Fatalf("no row of %s", beta)
	}
	lowerRow, ok := parentOf(tree, lower.ID)
	if !ok {
		t.Fatalf("the open button of %s has no row", beta)
	}
	if lowerRow.Bounds.Y < upperRow.Bounds.Y {
		upperRow, lowerRow = lowerRow, upperRow
	}

	// The column of the home stands in the frame, left of the list, on bg1.
	if p := f.pixelOf(4, list.Bounds.Y+list.Bounds.H/2); !sameAs(p, palette.Bg1) {
		t.Errorf("the frame beside the list is %v, want bg1 %v", p, palette.Bg1)
	}
	// The list border is the rule line.
	if p := f.pixelOf(list.Bounds.X, list.Bounds.Y+list.Bounds.H/2); !sameAs(p, palette.Rule) {
		t.Errorf("the list border is %v, want rule %v", p, palette.Rule)
	}
	// The row after another row has a rule line on its top edge.
	if p := f.pixelOf(lowerRow.Bounds.X+8, lowerRow.Bounds.Y); !sameAs(p, palette.Rule) {
		t.Errorf("the row separator above %s is %v, want rule %v", beta, p, palette.Rule)
	}
	// The selected row takes acc-soft over the card.
	if p, want := f.pixelOf(upperRow.Bounds.X+4, upperRow.Bounds.Y+upperRow.Bounds.H/2), tinted(palette.Card, palette.AccSoft); !sameAs(p, want) {
		t.Errorf("the selected row is %v, want acc-soft over card %v", p, want)
	}
	// The logo of the home is the soksak logo of the title bar, whose wordmark takes the brand text colour of the dark mode
	// (docs/spec/projects.md#project-home), and has no pixel of the warning color.
	// The chrome of the window draws its own logo above the home, so the home logo is the lowest node labelled soksak.
	logo, ok := lowestLabelled(tree, "soksak")
	if !ok {
		t.Fatal("the home has no logo")
	}
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	if text := searchDesignColor(t, declared.ChromeValue("brand-text-dark")); countNear(f, logo, text) == 0 {
		t.Errorf("the logo has no pixel of the brand text colour %v", text)
	}
	if got := countNear(f, logo, palette.Focus); got != 0 {
		t.Errorf("the logo has %d pixels of the warning color %v", got, palette.Focus)
	}
}

func TestTheProjectHomeNoteIsFg2(t *testing.T) {
	f, _, _ := twoProjects(t)
	f.run("core.projects.browse", nil)
	f.run("core.home.search", map[string]string{"query": "없는프로젝트zz"})
	palette := f.palette()
	note, ok := findNode(f.tester.ElementTree(), func(n ui.ElementNode) bool {
		return n.Text == "“없는프로젝트zz”와 맞는 프로젝트가 없다."
	})
	if !ok {
		t.Fatal("the no-result note is not drawn")
	}
	if p := brightest(f, note); !sameAs(p, palette.Fg2) {
		t.Errorf("the brightest pixel of the no-result note is %v, want fg2 %v", p, palette.Fg2)
	}
}

// The open badge is the Badge of the acc tone: its padding shows the rail tint at 15 percent over the row, which is selected here,
// so the row is acc-soft over the card (docs/spec/settings.md#controls, the badge mix of the settings theme).
func TestTheOpenBadgeOfTheProjectHomeIsTheAccBadge(t *testing.T) {
	host := &storedHost{projects: []map[string]any{storedProject(tab("tab-aaaaaa", "other"))}}
	host.open = []string{host.projects[0]["id"].(string)}
	f := newShell(t, host)
	f.settle()
	palette := f.palette()
	tree := f.tester.ElementTree()
	if !f.tester.HasText("열림") {
		t.Fatalf("the home shows %q, without the badge 열림", f.tester.Texts())
	}
	// The badge box is not an element of the tree, so its pill is found in the row of the open project: the row is selected, so its
	// background is acc-soft over the card, and the pill is the rail tint at 15 percent over it (docs/spec/settings.md#controls).
	open, ok := exposedNode(tree, "core.home.open", host.projects[0]["id"].(string))
	if !ok {
		t.Fatal("no row of the open project")
	}
	row, ok := parentOf(tree, open.ID)
	if !ok {
		t.Fatal("the open button has no row")
	}
	rowBase := tinted(palette.Card, palette.AccSoft)
	railTint := palette.Rail
	railTint.A = 38 // 15 percent of the full alpha
	want := tinted(rowBase, railTint)
	pill := 0
	for y := row.Bounds.Y; y < row.Bounds.Y+row.Bounds.H; y++ {
		for x := row.Bounds.X; x < row.Bounds.X+row.Bounds.W; x++ {
			if sameAs(f.pixelOf(x, y), want) {
				pill++
			}
		}
	}
	// The pill is about 40 by 20 points, so its background covers hundreds of pixels; the text of the badge only edges a few of them.
	if pill < 200 {
		t.Errorf("the open row has %d pixels of the badge tint %v, want the pill background of about 40 by 20 points", pill, want)
	}
}
