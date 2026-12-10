package workbench_test

import (
	"fmt"
	"image/color"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// nodeOfLabel is the first node of the tree whose label is label, with or without children.
func nodeOfLabel(nodes []ui.ElementNode, label string) (ui.ElementNode, bool) {
	for _, node := range nodes {
		if node.Label == label {
			return node, true
		}
		if found, ok := nodeOfLabel(node.Children, label); ok {
			return found, true
		}
	}
	return ui.ElementNode{}, false
}

// pixelsIn counts the device pixels of box, in DIPs, that are near want and near avoid.
func (f *shellFixture) pixelsIn(box ui.Rect, want, avoid color.RGBA) (int, int) {
	f.t.Helper()
	image := f.tester.Image()
	scale := float32(image.Bounds().Dx()) / f.tester.ElementTree()[0].Bounds.W
	wanted, avoided := 0, 0
	for y := int(box.Y * scale); y < int((box.Y+box.H)*scale); y++ {
		for x := int(box.X * scale); x < int((box.X+box.W)*scale); x++ {
			switch pixel := image.RGBAAt(x, y); {
			case near(pixel, want):
				wanted++
			case near(pixel, avoid):
				avoided++
			}
		}
	}
	return wanted, avoided
}

// The settings tab draws the surfaces, the lines and the states of the design (docs/design/settings-projects-plugins.html): the tab on
// bg1 (.win) and the menu on the card color (.c-nav), the shown menu item on acc-soft (.c-nav-i.on) and an item under the pointer on bg4
// (.c-nav-i:hover), the ring of a focused menu item in rail (:focus-visible), the box of a section and the line between its rows in rule
// (.c-card, .c-row), the thumb of a slider in a ring of bg1, the foot on bg1 (.c-foot), the undo toast on bg4 inside the edge line
// (.c-toast), the editor of a set inside the rail line (.set-edit), a category chip under the pointer with its line moved toward fg
// (.bl-cat:hover), a warn badge in warn and a neutral one in fg2 (.t-warn, .t-neutral), and the required plugins of a plugin page in fg2
// (.pl-v) (docs/spec/settings.md#menu, docs/spec/settings.md#controls, docs/spec/settings.md#saving-and-undo).
func TestTheSettingsTabDrawsTheColorsOfTheDesign(t *testing.T) {
	type colorCase struct {
		object string
		// check opens the state that draws the object and returns what the frame draws when it differs from the design.
		check func(t *testing.T) string
	}
	pixel := func(f *shellFixture, x, y float32, want color.RGBA) string {
		if got := f.pixelOf(x, y); !near(got, want) {
			return fmt.Sprintf("%v at (%v, %v), want %v", got, x, y, want)
		}
		return ""
	}
	look := func(t *testing.T) *shellFixture {
		f := opened(t)
		f.run("core.settings-tab.nav", map[string]any{"page": "look"})
		f.settle()
		return f
	}
	// plain is the position among the menu items and the bounds of the first item of a page that is not shown.
	plain := func(f *shellFixture) (int, ui.Rect) {
		for index, node := range exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.nav") {
			if node.Label != "모양" {
				return index, node.Bounds
			}
		}
		f.t.Fatal("the menu has no item of another page")
		return 0, ui.Rect{}
	}
	box := func(f *shellFixture) ui.Rect {
		node, ok := nodeOfLabel(f.tester.ElementTree(), "형태 카드")
		if !ok {
			f.t.Fatal("the page look has no box of the section 형태")
		}
		return node.Bounds
	}
	cases := []colorCase{
		{"the tab surface", func(t *testing.T) string {
			f := look(t)
			b := box(f)
			return pixel(f, b.X-3, b.Y+b.H/2, opaque(f.palette().Bg1))
		}},
		{"the menu surface", func(t *testing.T) string {
			f := look(t)
			_, item := plain(f)
			return pixel(f, item.X-2, item.Y+item.H/2, opaque(f.palette().Card))
		}},
		{"the shown menu item", func(t *testing.T) string {
			f := look(t)
			item := f.box("core.settings-tab.nav", "nav:look")
			p := f.palette()
			return pixel(f, item.X+3, item.Y+item.H/2, over(opaque(p.Card), p.AccSoft, float32(p.AccSoft.A)/255))
		}},
		{"the menu item under the pointer", func(t *testing.T) string {
			f := look(t)
			_, item := plain(f)
			f.tester.Move(item.X+item.W/2, item.Y+item.H/2)
			f.settle()
			return pixel(f, item.X+3, item.Y+item.H/2, opaque(f.palette().Bg4))
		}},
		{"the ring of a focused menu item", func(t *testing.T) string {
			f := look(t)
			index, item := plain(f)
			// The ring shows a focus that the keyboard moved (:focus-visible): the check focuses the item before it and moves on with Tab.
			// The focus of a part draws its rail line around the box of the item, so the line is the first point outside the item
			// (docs/spec/cases/part-focus.json, outline-offset 0 of the page).
			f.run("core.focus.set", map[string]any{"name": "core.settings-tab.nav", "index": index - 1})
			f.tester.Key(0, ui.KeyTab)
			f.settle()
			return pixel(f, item.X-1, item.Y+item.H/2, opaque(f.palette().Rail))
		}},
		{"the box of a section", func(t *testing.T) string {
			f := look(t)
			b := box(f)
			return pixel(f, b.X, b.Y+b.H/2, opaque(f.palette().Rule))
		}},
		{"the line between two rows", func(t *testing.T) string {
			f := look(t)
			b := box(f)
			p := f.palette()
			rule, edge := f.pixelsIn(ui.Rect{X: b.X + 2, Y: b.Y + 2, W: 1, H: b.H - 4}, opaque(p.Rule), opaque(p.Edge))
			if rule == 0 || edge > 0 {
				return fmt.Sprintf("%d pixels of rule and %d of edge across the rows, want rule only", rule, edge)
			}
			return ""
		}},
		{"the ring of the thumb of a slider", func(t *testing.T) string {
			f := look(t)
			f.tester.SetScale(tokenScale)
			track := exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.set")[0].Bounds
			p := f.palette()
			// The thumb stands inside the track from side to side and stands out of it above and below.
			around := ui.Rect{X: track.X, Y: track.Y - 8, W: track.W, H: track.H + 16}
			bg1, bg := f.pixelsIn(around, opaque(p.Bg1), opaque(p.Bg))
			if bg1 == 0 || bg > 0 {
				return fmt.Sprintf("%d pixels of bg1 and %d of bg around the slider, want bg1 only", bg1, bg)
			}
			return ""
		}},
		{"the foot", func(t *testing.T) string {
			f := look(t)
			text, ok := f.tester.Find("바꾼 값은 바로 저장된다")
			if !ok {
				return "the foot draws no text 바꾼 값은 바로 저장된다"
			}
			return pixel(f, text.X+text.W+3, text.Y+text.H/2, opaque(f.palette().Bg1))
		}},
		{"the fill of the undo toast", func(t *testing.T) string {
			f := look(t)
			f.run("core.settings.change", map[string]any{"key": "gap", "value": 20, "scope": "common"})
			f.settle()
			toast := f.box("core.settings-tab.toast", "")
			return pixel(f, toast.X+3, toast.Y+toast.H/2, opaque(f.palette().Bg4))
		}},
		{"the line of the undo toast", func(t *testing.T) string {
			f := look(t)
			f.run("core.settings.change", map[string]any{"key": "gap", "value": 20, "scope": "common"})
			f.settle()
			toast := f.box("core.settings-tab.toast", "")
			return pixel(f, toast.X, toast.Y+toast.H/2, opaque(f.palette().Edge))
		}},
		{"the line of the editor of a set", func(t *testing.T) string {
			f := opened(t)
			f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
			f.click("core.settings-tab.create", "")
			f.settle()
			fields := exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.set-title")
			field := fields[len(fields)-1].Bounds
			p := f.palette()
			pane := f.box("core.settings-tab.pane", "")
			left := ui.Rect{X: pane.X, Y: field.Y + field.H/2, W: field.X - 2 - pane.X, H: 1}
			rail, edge := f.pixelsIn(left, opaque(p.Rail), opaque(p.Edge))
			if rail == 0 || edge > 0 {
				return fmt.Sprintf("%d pixels of rail and %d of edge before the name field, want rail only", rail, edge)
			}
			return ""
		}},
		{"a category chip under the pointer", func(t *testing.T) string {
			index := registryOf(map[string][]string{"aaa": {"1.0.0"}})
			index["plugins"].([]any)[0].(map[string]any)["categories"] = []string{"tool"}
			f := pluginShell(t, &pluginsHost{registry: "file:///registry/index.json", index: index}, "")
			f.run("core.settings.open", nil)
			f.run("core.settings-tab.nav", map[string]string{"page": "browse"})
			chip := f.box("core.settings-tab.browse-category", "browse-category:tool")
			f.tester.Move(chip.X+chip.W/2, chip.Y+chip.H/2)
			f.settle()
			// The chip may start at a fraction of a point and its ends are round, so the line of one point is read at the token scale, at
			// the middle of its straight top.
			f.tester.SetScale(tokenScale)
			declared, err := workbench.ReadDeclarations()
			if err != nil {
				t.Fatal(err)
			}
			p := f.palette()
			share := float32(declared.ChromeNumber("set-hover-edge-mix", "%")) / 100
			return pixel(f, chip.X+chip.W/2, chip.Y+0.5, over(opaque(p.Line2), p.Fg, share))
		}},
		{"a warn badge", func(t *testing.T) string {
			f := previewWithDependency(t, "zzz")
			f.run("core.settings.open", nil)
			f.run("core.settings-tab.plugin", map[string]any{"plugin": "aaa"})
			f.tester.SetScale(tokenScale)
			if n := tokenPixels(f, revealText(f, "함께 설치됨"), opaque(f.palette().Warn)); n == 0 {
				return "the badge 함께 설치됨 has no pixel of the warn token"
			}
			return ""
		}},
		{"a neutral badge", func(t *testing.T) string {
			plugins := &pluginsHost{registry: "file:///registry/index.json", index: registryOf(map[string][]string{"off": {"1.0.0"}})}
			plugins.plugins = map[string]map[string]any{"off": {"version": "1.0.0", "enabled": false, "sidecars": map[string]string{}}}
			f := pluginShell(t, plugins, "")
			f.run("core.settings.open", nil)
			f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
			if n, ok := fg2Glyphs(t, f, "꺼짐"); !ok || n == 0 {
				return "the badge 꺼짐 has no pixel of the fg2 token"
			}
			return ""
		}},
		{"the required plugins of a plugin page", func(t *testing.T) string {
			f := previewWithDependency(t, "zzz")
			f.run("core.settings.open", nil)
			f.run("core.settings-tab.plugin", map[string]any{"plugin": "aaa"})
			if n, ok := fg2Glyphs(t, f, "Name of zzz"); !ok || n == 0 {
				return "the required plugin Name of zzz has no pixel of the fg2 token"
			}
			return ""
		}},
	}
	var found []string
	for _, c := range cases {
		t.Run(c.object, func(t *testing.T) {
			if drawn := c.check(t); drawn != "" {
				found = append(found, c.object+": "+drawn)
				t.Error(drawn)
			}
		})
	}
	if len(found) > 0 {
		t.Logf("%d differences:\n%s", len(found), strings.Join(found, "\n"))
	}
}
