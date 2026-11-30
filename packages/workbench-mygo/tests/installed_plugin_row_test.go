package workbench_test

import (
	"cmp"
	"fmt"
	"slices"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// A plugin row of Installed is a grid of the lead and the action column set-control-w wide, set-plugin-row-gap apart, with the
// padding set-plugin-row-pad-y above and below and set-plugin-row-pad-x at each side; the actions stand at the start of their column,
// the badges stand in the name line of the lead,
// the rows of the list follow one another without a gap, and the tool row and the browse card stand outside the card of the rows
// (docs/spec/settings.md#installed).
func TestTheInstalledPageDrawsThePluginRowsOfTheDesign(t *testing.T) {
	plugins := enabledPlugins("card", "terminal")
	plugins.plugins["terminal"]["enabled"] = false
	f := categoryShell(t, plugins, settingsWithTerminal)
	f.clickQuiet("core.chrome.settings", "")
	f.runQuiet("core.settings-tab.nav", map[string]any{"page": "installed"})
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	metric := func(name string) float32 {
		value, ok := declared.Metric(name)
		if !ok {
			t.Fatalf("the declaration has no metric %s", name)
		}
		return float32(value)
	}
	padY, padX, gap, controlW := metric("set-plugin-row-pad-y"), metric("set-plugin-row-pad-x"), metric("set-plugin-row-gap"), metric("set-control-w")
	terminal := exposedNodeOf(f, "core.settings-tab.plugin-row", "terminal")
	// Each row after the first starts under the edge line at the end of the row before it, with no gap of a group.
	rows := exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.plugin-row")
	slices.SortFunc(rows, func(a, b ui.ElementNode) int { return cmp.Compare(a.Bounds.Y, b.Bounds.Y) })
	if len(rows) < 2 {
		t.Fatalf("Installed shows %d plugin rows, not the rows of card and terminal", len(rows))
	}
	edge := f.palette().BorderWidth
	for index := 1; index < len(rows); index++ {
		before, after := rows[index-1].Bounds, rows[index].Bounds
		if gapY := after.Y - (before.Y + before.H); gapY < edge-0.5 || gapY > edge+0.5 {
			t.Errorf("row %d %+v starts %v below the end of row %d %+v, not under the edge line %v", index, after, gapY, index-1, before, edge)
		}
	}
	for _, row := range []struct{ id string }{{"card"}, {"terminal"}} {
		bounds := exposedNodeOf(f, "core.settings-tab.plugin-row", row.id).Bounds
		open := exposedNodeOf(f, "core.settings-tab.plugin", "plugin:"+row.id).Bounds
		if start, end := bounds.X+bounds.W-padX-controlW, bounds.X+bounds.W-padX; open.X < start-0.5 || open.X+open.W > end+0.5 {
			t.Errorf("the open button %+v of %s stands outside the action column from %v to %v of its row %+v", open, row.id, start, end, bounds)
		}
		if above := open.Y - bounds.Y; above < padY-0.5 {
			t.Errorf("the open button of %s stands %v below the top of its row %+v, inside the padding %v", row.id, above, bounds, padY)
		}
		if below := bounds.Y + bounds.H - (open.Y + open.H); below < padY-0.5 {
			t.Errorf("the open button of %s ends %v above the end of its row %+v, inside the padding %v", row.id, below, bounds, padY)
		}
	}
	// The actions stand in one line at the start of the action column, space-2 apart, as the design's .pl-go.
	space2 := metric("space-2")
	cardRow := exposedNodeOf(f, "core.settings-tab.plugin-row", "card")
	switchBox := exposedNodeOf(f, "core.settings-tab.plugins.switch", "plugin:card").Bounds
	openBox := exposedNodeOf(f, "core.settings-tab.plugin", "plugin:card").Bounds
	if start := cardRow.Bounds.X + cardRow.Bounds.W - padX - controlW; switchBox.X < start-0.5 || switchBox.X > start+0.5 {
		t.Errorf("the switch of card starts at %v, not at the start %v of the action column of its row %+v", switchBox.X, start, cardRow.Bounds)
	}
	if apart := openBox.X - (switchBox.X + switchBox.W); apart < space2-0.5 || apart > space2+0.5 {
		t.Errorf("the switch %+v and the open button %+v of card stand %v apart, not space-2 %v", switchBox, openBox, apart, space2)
	}
	// The lead holds the mark and the head set-plugin-lead-gap apart, and the name line the name and the badges set-plugin-lab-gap apart.
	name, ok := nodeLabeled(terminal.Children, terminal.Label)
	if !ok {
		t.Fatalf("the row of terminal holds no text of its name %q", terminal.Label)
	}
	if at := terminal.Bounds.X + padX + metric("mark") + metric("set-plugin-lead-gap"); name.Bounds.X < at-0.5 || name.Bounds.X > at+0.5 {
		t.Errorf("the name of terminal starts at %v, not the mark and set-plugin-lead-gap after the padding, %v", name.Bounds.X, at)
	}
	badge := exposedNodeOf(f, "core.settings-tab.badge", "꺼짐").Bounds
	if apart := badge.X - (name.Bounds.X + name.Bounds.W); apart < metric("set-plugin-lab-gap")-0.5 || apart > metric("set-plugin-lab-gap")+0.5 {
		t.Errorf("the badge 꺼짐 %+v stands %v after the name %+v, not set-plugin-lab-gap", badge, apart, name.Bounds)
	}
	lead := terminal.Bounds.X + terminal.Bounds.W - padX - controlW - gap
	// The tool row stands outside the card of the rows: the search starts at the outer edge of the card, the edge line before the first
	// row, and ends space-3 and the edge line above it.
	search := exposedNodeOf(f, "core.settings-tab.search", "").Bounds
	first := rows[0].Bounds
	if at := first.X - edge; search.X < at-0.5 || search.X > at+0.5 {
		t.Errorf("the search %+v starts at %v, not at the outer edge %v of the card of the rows", search, search.X, at)
	}
	if filter := exposedNodeOf(f, "core.settings-tab.segmented", "").Bounds; filter.X-(search.X+search.W) < space2-0.5 || filter.X-(search.X+search.W) > space2+0.5 {
		t.Errorf("the filter %+v stands %v after the search %+v, not space-2", filter, filter.X-(search.X+search.W), search)
	}
	if search.Y+search.H > first.Y-edge-metric("space-3")+0.5 {
		t.Errorf("the search %+v ends at %v, not space-3 above the first row %+v", search, search.Y+search.H, first)
	}
	if badge.X < terminal.Bounds.X+padX-0.5 || badge.X+badge.W > lead+0.5 {
		t.Errorf("the badge 꺼짐 %+v stands outside the lead of its row, which ends at %v: %+v", badge, lead, terminal.Bounds)
	}
}

// Every plugin row of Installed holds its switch in the element tree, also a row below the visible part of the pane, so element.rect
// and element.act find the switch of every listed plugin as the web workbench finds it (docs/spec/exposure.md#user-interface).
func TestEveryPluginRowOfInstalledExposesItsSwitch(t *testing.T) {
	ids := []string{}
	for index := 0; index < 24; index++ {
		ids = append(ids, fmt.Sprintf("probe%02d", index))
	}
	f := categoryShell(t, enabledPlugins(ids...), settingsWithTerminal)
	f.tester.SetSize(1200, 640)
	f.tester.Frame()
	f.clickQuiet("core.chrome.settings", "")
	f.runQuiet("core.settings-tab.nav", map[string]any{"page": "installed"})
	for index, id := range ids {
		if _, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.plugins.switch", "plugin:"+id); !ok {
			t.Fatalf("the switch of the row %d of %d, %s, is not in the element tree", index+1, len(ids), id)
		}
	}
}
