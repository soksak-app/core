package workbench

// The tab files of the surfaces tab-files/<surface>/ (docs/spec/native-surfaces.md#data-files, docs/spec/projects.md#persistence): the
// data files that a view names with tab true live as long as the tab state of its surface, so the window removes the folder of a surface on
// the paths that remove the entry of its tab state: after the layout write that drops its tab, with the folders of the tab overlays of that
// tab, at the end of a modal, and by the reconciliation at load. core.modal.place moves the folder of a modal to its new tab, and a tab file
// call of that tab runs after the move.

import (
	"fmt"
	"slices"
	"strings"
)

// tabFilesOrder is the order of the calls of the folders of the tab files and of the tab file calls of the views, so a call of the files of a
// placed modal reaches the host after the move of its folder.
const tabFilesOrder = "tab files"

// TabFiles removes and moves the folders of the tab files of the surfaces through the workspace kinds of the host.
type TabFiles struct {
	calls *Calls
	emit  func(level, name string, fields map[string]any)
}

// NewTabFiles returns the tab files over the host calls of the window; emit writes an event of the log.
func NewTabFiles(calls *Calls, emit func(level, name string, fields map[string]any)) *TabFiles {
	return &TabFiles{calls: calls, emit: emit}
}

// list answers with the surfaces that have a folder of tab files, in name order.
func (f *TabFiles) list(answer func(surfaces []string, err error)) {
	f.calls.CallInOrder(tabFilesOrder, "workspace", map[string]any{"kind": "tabFiles"}, func(value any, err error) {
		if err != nil {
			answer(nil, err)
			return
		}
		switch listed := value.(type) {
		case []string:
			answer(listed, nil)
		case []any:
			surfaces := make([]string, 0, len(listed))
			for _, item := range listed {
				surface, ok := item.(string)
				if !ok {
					answer(nil, fmt.Errorf("workspace answered with %T in the tab files, not a surface id", item))
					return
				}
				surfaces = append(surfaces, surface)
			}
			answer(surfaces, nil)
		default:
			answer(nil, fmt.Errorf("workspace answered with %T, not the surfaces with tab files", value))
		}
	})
}

// remove removes the folders of surfaces and answers with the first error once each removal answered.
func (f *TabFiles) remove(surfaces []string, answer func(err error)) {
	left := len(surfaces)
	if left == 0 {
		answer(nil)
		return
	}
	var first error
	for _, surface := range surfaces {
		f.calls.CallInOrder(tabFilesOrder, "workspace", map[string]any{"kind": "tabFilesRemove", "tab": surface}, func(_ any, err error) {
			if first == nil {
				first = err
			}
			left--
			if left == 0 {
				answer(first)
			}
		})
	}
}

// overlayOfOne tells whether surface is a tab overlay of one of tabs, overlay/<tab id>/<overlay>, whose last "/" ends the tab id.
func overlayOfOne(surface string, tabs []string) bool {
	rest, ok := strings.CutPrefix(surface, "overlay/")
	end := strings.LastIndex(rest, "/")
	return ok && end > 0 && slices.Contains(tabs, rest[:end])
}

// Remove removes the folders of tabs and of their tab overlays. The caller runs it after the layout write that drops them is confirmed, so
// a refused write removes none.
func (f *TabFiles) Remove(tabs []string, answer func(err error)) {
	f.list(func(listed []string, err error) {
		if err != nil {
			answer(err)
			return
		}
		dropped := slices.DeleteFunc(listed, func(surface string) bool { return !slices.Contains(tabs, surface) && !overlayOfOne(surface, tabs) })
		f.remove(dropped, answer)
	})
}

// Reconcile removes the folder of each listed surface that kept does not keep, each after its event workbench.tab.files.orphan.
func (f *TabFiles) Reconcile(kept func(surface string) bool, answer func(err error)) {
	f.list(func(listed []string, err error) {
		if err != nil {
			answer(err)
			return
		}
		orphans := slices.DeleteFunc(listed, kept)
		for _, surface := range orphans {
			f.emit("info", "workbench.tab.files.orphan", map[string]any{"surface": surface})
		}
		f.remove(orphans, answer)
	})
}

// Ended removes the folder of a modal that ended, whose tab state ends with it.
func (f *TabFiles) Ended(surface string, answer func(err error)) { f.remove([]string{surface}, answer) }

// Move moves the folder of a modal to the tab that core.modal.place makes of it, before the modal ends.
func (f *TabFiles) Move(surface, to string, answer func(err error)) {
	f.calls.CallInOrder(tabFilesOrder, "workspace", map[string]any{"kind": "tabFilesMove", "tab": surface, "to": to}, func(_ any, err error) {
		answer(err)
	})
}

// Call sends a tab file call of a view after the calls of the folders that started before it, so the files of a placed modal are in the
// folder of its new tab.
func (f *TabFiles) Call(name string, request map[string]any, answer func(value any, err error)) {
	f.calls.CallInOrder(tabFilesOrder, name, request, answer)
}
