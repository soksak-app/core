package workbench_test

import (
	"context"
	"encoding/json"
	"slices"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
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

// The tab files of a modal live as long as its tab state (docs/spec/native-surfaces.md#data-files): core.modal.place moves them to the new
// tab, which starts with the tab state of the modal, and the end of a modal removes them.
func TestAModalKeepsItsTabFilesAsLongAsItsTabState(t *testing.T) {
	stored := &surfaceHost{}
	stored.installed = modalDocument
	stored.projects = []map[string]any{storedProject(map[string]any{"id": "tab-aaaaaa", "plugin": "notes", "title": "a", "role": nil, "params": map[string]any{"url": "https://a.test/"}})}
	base := stored.table()["workspace"]
	var moved, removed [][]string
	stored.calls = map[string]workbench.HostCall{
		"workspace": func(ctx context.Context, argument json.RawMessage) (any, error) {
			var request struct{ Kind, Tab, To string }
			if err := json.Unmarshal(argument, &request); err != nil {
				return nil, err
			}
			switch request.Kind {
			case "tabFiles":
				return []string{}, nil
			case "tabFilesMove":
				moved = append(moved, []string{request.Tab, request.To})
				return nil, nil
			case "tabFilesRemove":
				removed = append(removed, []string{request.Tab})
				return nil, nil
			}
			return base(ctx, argument)
		},
	}
	f := newTabApp(t, stored, modalDocument)
	f.command("core.project.activate", map[string]string{"id": "prj-a"})
	placedModal := f.openModal(outside, "https://sign.test/a", map[string]any{"side": "right", "neighbour": true})
	result, failure := f.run(outside, "core.modal.place", map[string]any{"tab": placedModal})
	if failure != "" {
		t.Fatalf("the place failed: %s", failure)
	}
	tab := result.(map[string]any)["tab"].(string)
	equal(t, moved, [][]string{{placedModal, tab}})
	if slices.ContainsFunc(removed, func(call []string) bool { return call[0] == tab }) {
		t.Fatalf("the place removed the files of the new tab: %v", removed)
	}
	closedModal := f.openModal(outside, "https://sign.test/b", nil)
	if _, failure := f.run(outside, "core.modal.close", map[string]any{"tab": closedModal}); failure != "" {
		t.Fatalf("the close failed: %s", failure)
	}
	if !slices.ContainsFunc(removed, func(call []string) bool { return call[0] == closedModal }) {
		t.Fatalf("the end of the modal %s removed %v", closedModal, removed)
	}
}
