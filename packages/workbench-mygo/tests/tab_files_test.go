package workbench_test

import (
	"encoding/json"
	"slices"
	"testing"
)

// The tab files of a surface live as long as its tab state (docs/spec/native-surfaces.md#data-files, docs/spec/projects.md#persistence):
// the start removes the folders of the surfaces that no layout keeps, by the rule of the tab state store, and the close of a tab removes
// the folders of the tab and of its tab overlays after the layout write, as the page does.
func TestTheStartAndTheCloseOfATabRemoveItsTabFiles(t *testing.T) {
	stored := &storedHost{projects: []map[string]any{storedProject(tab("tab-aaaaaa", "notes"), tab("tab-bbbbbb", "notes"))},
		tabFileSurfaces: []string{"overlay/tab-bbbbbb/guiprobe.gui", "overlay/tab-gone/guiprobe.gui", "spc-aaaaaa/left/fieldprobe.tree",
			"spc-gone/left/fieldprobe.tree", "tab-aaaaaa", "tab-bbbbbb", "tab-gone"}}
	f := newTabShell(t, stored)
	f.settle()
	slices.Sort(f.tabFilesRemoved)
	equal(t, f.tabFilesRemoved, []string{"overlay/tab-gone/guiprobe.gui", "spc-gone/left/fieldprobe.tree", "tab-gone"})
	f.tabFilesRemoved = nil
	f.open(t)
	if _, err := f.shell.Registry().Run("core.tab.close", json.RawMessage(`{"tab":"tab-bbbbbb"}`)); err != nil {
		t.Fatal(err)
	}
	f.pending.drain(t)
	f.settle()
	slices.Sort(f.tabFilesRemoved)
	equal(t, f.tabFilesRemoved, []string{"overlay/tab-bbbbbb/guiprobe.gui", "tab-bbbbbb"})
}
