package workbench_test

import (
	"cmp"
	"slices"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// A plugin row of Installed is a grid of the lead and the action column set-control-w wide, set-plugin-row-gap apart, with the
// padding set-plugin-row-pad-y above and below and set-plugin-row-pad-x at each side; the badges stand in the name line of the lead,
// and the rows of the list follow one another without a gap (docs/spec/settings.md#installed).
func TestAnInstalledPluginRowKeepsItsBadgesInTheLeadInsideItsPadding(t *testing.T) {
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
		if end := bounds.X + bounds.W - padX; open.X+open.W < end-0.5 || open.X+open.W > end+0.5 {
			t.Errorf("the open button of %s ends at %v, not at the end of the row %+v less its padding %v", row.id, open.X+open.W, bounds, padX)
		}
		if above := open.Y - bounds.Y; above < padY-0.5 {
			t.Errorf("the open button of %s stands %v below the top of its row %+v, inside the padding %v", row.id, above, bounds, padY)
		}
		if below := bounds.Y + bounds.H - (open.Y + open.H); below < padY-0.5 {
			t.Errorf("the open button of %s ends %v above the end of its row %+v, inside the padding %v", row.id, below, bounds, padY)
		}
	}
	badge := exposedNodeOf(f, "core.settings-tab.badge", "꺼짐").Bounds
	lead := terminal.Bounds.X + terminal.Bounds.W - padX - controlW - gap
	if badge.X < terminal.Bounds.X+padX-0.5 || badge.X+badge.W > lead+0.5 {
		t.Errorf("the badge 꺼짐 %+v stands outside the lead of its row, which ends at %v: %+v", badge, lead, terminal.Bounds)
	}
}
