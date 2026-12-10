package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// homeButtonNode returns the first button with label in tree order.
func homeButtonNode(nodes []ui.ElementNode, label string) (ui.ElementNode, bool) {
	for _, node := range nodes {
		if node.Role == ui.RoleButton && node.Label == label {
			return node, true
		}
		if found, ok := homeButtonNode(node.Children, label); ok {
			return found, true
		}
	}
	return ui.ElementNode{}, false
}

// buttonInkRuns returns the x ranges, in DIPs, of the ink on the text band of a button, relative to the left edge of the button.
// Runs split at a gap of 3 DIPs. The background is the pixel at the top edge of the button, in its middle.
func buttonInkRuns(f *shellFixture, button ui.ElementNode) [][2]float32 {
	img := f.tester.Image()
	scale := float32(img.Bounds().Dx()) / f.tester.ElementTree()[0].Bounds.W
	bg := img.RGBAAt(int((button.Bounds.X+button.Bounds.W/2)*scale), int((button.Bounds.Y+2)*scale))
	ink := func(px, py int) bool {
		c := img.RGBAAt(px, py)
		diff := func(a, b uint8) int {
			if a > b {
				return int(a - b)
			}
			return int(b - a)
		}
		return diff(c.R, bg.R)+diff(c.G, bg.G)+diff(c.B, bg.B) > 90
	}
	left, right := int(button.Bounds.X*scale), int((button.Bounds.X+button.Bounds.W)*scale)
	top, bottom := int((button.Bounds.Y+button.Bounds.H*0.3)*scale), int((button.Bounds.Y+button.Bounds.H*0.7)*scale)
	gap := int(3 * scale)
	var runs [][2]float32
	last := -1000
	for px := left + 1; px < right-1; px++ {
		any := false
		for py := top; py < bottom && !any; py++ {
			any = ink(px, py)
		}
		if !any {
			continue
		}
		if len(runs) == 0 || px-last > gap {
			runs = append(runs, [2]float32{float32(px) / scale, float32(px) / scale})
		}
		runs[len(runs)-1][1] = float32(px+1) / scale
		last = px
	}
	for i := range runs {
		runs[i][0] -= button.Bounds.X
		runs[i][1] -= button.Bounds.X
	}
	return runs
}

// labelBearing returns the distance, in DIPs, from the start of the box of label to its first ink, and the width of its ink, when the
// label is drawn alone at x 0 in the font, the size and the weight given, fg on bg, and its ink is read as buttonInkRuns reads it. The first
// glyph of a label starts its ink after its left side bearing, which the font gives and the design does not state: on Linux the ink
// of the label of the open folder button starts 1 point into its box and that of the new project button at its start.
func labelBearing(f *shellFixture, label, font string, size float32, weight int) (float32, float32) {
	f.t.Helper()
	palette := f.palette()
	tester := ui.NewTester(func(c *ui.Context) {
		ui.Row(c).Size(400, 40).Background(palette.Bg).AlignItems(ui.Center).Children(func() {
			ui.Text(c, label).SingleLine().Font(font).FontSize(size).FontWeight(weight).TextColor(palette.Fg)
		})
	}, 400, 40)
	tester.Frame()
	img := tester.Image()
	bg := img.RGBAAt(399, 1)
	diff := func(a, b uint8) int {
		if a > b {
			return int(a - b)
		}
		return int(b - a)
	}
	first, last := -1, -1
	for px := 0; px < 400; px++ {
		for py := 0; py < 40; py++ {
			if c := img.RGBAAt(px, py); diff(c.R, bg.R)+diff(c.G, bg.G)+diff(c.B, bg.B) > 90 {
				if first < 0 {
					first = px
				}
				last = px
				break
			}
		}
	}
	if first < 0 {
		f.t.Fatalf("the label %s draws no ink alone", label)
	}
	return float32(first), float32(last + 1 - first)
}

// TestTheHomeActionButtonsDrawTheirIconBeforeTheLabel checks each action button of the home (docs/design/settings-projects-plugins.html, .ln-acts): the icon
// of the declared size act-icon stands at the button's padding u-6, and the label starts the declared gap home-acts-gap after it.
// The icon is decorative for assistive technology, so the check reads its ink in the frame. The ink of the label starts at the start
// of its box and the left side bearing of its first glyph, which labelBearing measures in the font, at the size and in the weight of the
// label: the declared UI font ui-font, set-text (12.5) and set-btn-weight (500), as .c-btn of the design declares and the spec
// homeActionButton draws (docs/spec/components/home.json).
func TestTheHomeActionButtonsDrawTheirIconBeforeTheLabel(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	chrome := declaredChrome(t)
	iconSize, gap, pad := chrome["act-icon"], chrome["home-acts-gap"], chrome["u-6"]
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	font := declared.ChromeValue("ui-font")
	size := float32(declared.ChromeNumber("set-text", "px"))
	weight := int(declared.ChromeNumber("set-btn-weight", ""))
	for _, label := range []string{"새 프로젝트", "폴더 열기", "git 저장소 가져오기"} {
		button, ok := homeButtonNode(f.tester.ElementTree(), label)
		if !ok {
			t.Fatalf("the action button %s is not drawn", label)
		}
		runs := buttonInkRuns(f, button)
		if len(runs) < 2 {
			t.Errorf("the action button %s has %d ink runs, want the icon and the label", label, len(runs))
			continue
		}
		iconStart, iconEnd := runs[0][0], runs[0][1]
		labelStart, labelInk := runs[1][0], runs[len(runs)-1][1]-runs[1][0]
		if iconStart < pad-0.5 || iconEnd > pad+iconSize+0.5 {
			t.Errorf("the first ink of %s spans %v to %v, want the icon inside %v to %v", label, iconStart, iconEnd, pad, pad+iconSize)
			continue
		}
		bearing, alone := labelBearing(f, label, font, size, weight)
		if labelInk < alone-1 || labelInk > alone+1 {
			t.Errorf("the ink of the label %s is %v wide in the button and %v alone at %v points: the button draws another font, size or weight", label, labelInk, alone, size)
			continue
		}
		if want := pad + iconSize + gap; labelStart-bearing < want-1 || labelStart-bearing > want+1 {
			t.Errorf("the box of the label %s starts at %v (its ink at %v, %v after the box), want %v after the icon", label, labelStart-bearing, labelStart, bearing, want)
		}
	}
}
