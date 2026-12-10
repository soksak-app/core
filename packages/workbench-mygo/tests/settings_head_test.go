package workbench_test

import (
	"image/color"
	"testing"

	"github.com/egoist/mygo/ui"
)

// The head of a settings page has the height of its content, so the scrolling pane starts below the last line of the head and covers
// none of it: the scope row of the page look stands above the pane (docs/spec/settings.md#pages).
func TestThePaneStartsBelowTheContentOfTheHead(t *testing.T) {
	f := layoutShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	f.runQuiet("core.settings.open", nil)
	f.settle()
	pane := f.box("core.settings-tab.pane", "")
	var scopes *ui.ElementNode
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for i := range nodes {
			if nodes[i].Label == "설정 범위" {
				scopes = &nodes[i]
			}
			walk(nodes[i].Children)
		}
	}
	walk(f.tester.ElementTree())
	if scopes == nil {
		t.Fatalf("the page 모양 has no scope row: %q", f.tester.Texts())
	}
	if bottom := scopes.Bounds.Y + scopes.Bounds.H; bottom > pane.Y+0.5 {
		t.Fatalf("the scope row ends at y %v, below the start of the pane at y %v, which covers it", bottom, pane.Y)
	}
}

// sectionNode is the widest labelled group of the pane whose label is name: the element of the section of that name.
func sectionNode(f *shellFixture, name string) (ui.ElementNode, bool) {
	var found ui.ElementNode
	ok := false
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			if node.Role == ui.RoleGroup && node.Label == name && (!ok || node.Bounds.W > found.Bounds.W) {
				found, ok = node, true
			}
			walk(node.Children)
		}
	}
	walk(f.tester.ElementTree())
	return found, ok
}

// Every section of every page of the settings tab is the section of the design: its label in the text color above the box of its rows,
// whose rule line (.c-card of the design) stands at the start of the section (docs/spec/settings.md#pages).
func TestEverySectionOfTheSettingsTabDrawsTheBoxAndTheLabel(t *testing.T) {
	f := categoryShell(t, enabledPlugins("card"), settingsWithTerminal)
	f.tester.SetSize(1200, 4000)
	f.clickQuiet("core.chrome.settings", "")
	palette := f.palette()
	edge, fg := opaque(palette.Rule), opaque(palette.Fg)
	near := func(a, b color.RGBA, by int) bool {
		d := func(x, y uint8) bool { return int(x)-int(y) < by && int(y)-int(x) < by }
		return d(a.R, b.R) && d(a.G, b.G) && d(a.B, b.B)
	}
	check := func(page string, sections ...string) {
		f.pending.drain(f.t)
		f.tester.Frame()
		img := f.tester.Image()
		scale := float32(img.Bounds().Dx()) / f.tester.ElementTree()[0].Bounds.W
		pixel := func(x, y float32) color.RGBA { return img.RGBAAt(int(x*scale), int(y*scale)) }
		for _, name := range sections {
			group, ok := sectionNode(f, name)
			if !ok {
				t.Errorf("the page %s has no section %s", page, name)
				continue
			}
			// The edge of the box at the start of the section, three quarters down the section, where the box stands below the label. The
			// section of Browse is the column settingsBrowseColumn, its head, its rows and its row of more without the box of a section on
			// every host (F1987-37.56, docs/spec/components/settings.json), so it has its label and no box.
			x, y := group.Bounds.X+0.5, group.Bounds.Y+group.Bounds.H*3/4
			if got := pixel(x, y); page != "browse" && !near(got, edge, 4) {
				t.Errorf("the section %s of the page %s has %v at the start of its box; want the rule line %v", name, page, got, edge)
			}
			label, found := f.tester.Find(name)
			inked := false
			for ly := label.Y; found && ly < label.Y+label.H && !inked; ly += 0.5 {
				for lx := label.X; lx < label.X+label.W; lx += 0.5 {
					if near(pixel(lx, ly), fg, 24) {
						inked = true
						break
					}
				}
			}
			if !inked {
				t.Errorf("the label of the section %s of the page %s has no pixel of the text color %v", name, page, fg)
			}
		}
	}
	pages := []struct {
		page     string
		sections []string
	}{
		{"look", []string{"테마", "형태", "표시"}},
		{"workspace", []string{"프로젝트", "프로젝트 폴더", "위치", "사이드바", "사이드바 크기"}},
		// The sets page has no group title, so it has no section label (docs/spec/settings.md#sidebar-sets).
		{"sets", nil},
		{"behavior", []string{"언어", "메모리", "알림"}},
		// The group Account has no rows in this fixture, so it draws its label and no box; the box check covers the setup section.
		{"agents", []string{"연동 상태"}},
		{"diag", []string{"진단"}},
		{"installed", []string{"설치된 플러그인"}},
		{"browse", []string{"플러그인 찾아보기"}},
	}
	for _, each := range pages {
		f.runQuiet("core.settings-tab.nav", map[string]any{"page": each.page})
		check(each.page, each.sections...)
	}
	f.runQuiet("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.clickQuiet("core.settings-tab.plugin", "plugin:card")
	check("plugin:card", "창 사이드바", "카드 사이드바")
}
