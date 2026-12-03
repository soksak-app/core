package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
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

// TestTheHomeActionButtonsDrawTheirIconBeforeTheLabel checks each action button of the home (docs/design/settings-projects-plugins.html, .ln-acts): the icon
// of the declared size act-icon stands at the button's padding space-3, and the label starts the declared gap home-acts-gap after it.
// The icon is decorative for assistive technology, so the check reads its ink in the frame.
func TestTheHomeActionButtonsDrawTheirIconBeforeTheLabel(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	chrome := declaredChrome(t)
	iconSize, gap, pad := chrome["act-icon"], chrome["home-acts-gap"], chrome["space-3"]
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
		labelStart := runs[1][0]
		if iconStart < pad-0.5 || iconEnd > pad+iconSize+0.5 {
			t.Errorf("the first ink of %s spans %v to %v, want the icon inside %v to %v", label, iconStart, iconEnd, pad, pad+iconSize)
			continue
		}
		if want := pad + iconSize + gap; labelStart < want-1 || labelStart > want+1 {
			t.Errorf("the label of %s starts at %v, want %v after the icon", label, labelStart, want)
		}
	}
}
