package workbench

import (
	"slices"
)

// The sidebar list of Workspace (docs/spec/settings.md#pages): one row per side in the order of sidebarOrder. Each row shows its
// number, its name, the badge of a project override and the caption of the shortcuts below the list, and its controls are the set
// select, the on/off switch and the order buttons, as packages/workbench/settings-sides.js draws them.

// sideFocusNote is the note of a window side that the workspace hides while the plugin links a set to it (docs/spec/settings.md#plugin-page).
const sideFocusNote = "포커스 동안만 보임"

// sideShortcuts is the caption below the list. Its order is fixed, whatever the placement order of the sides is.
const sideShortcuts = "⌘B 왼쪽 · ⌥⌘B 오른쪽 · ⇧⌘J 위 · ⌘J 아래"

// sideList says which setting list a sidebar list edits: the workspace list (sidebarOrder, with the switches of the sides) or the list of a
// plugin (<plugin>.win.order or <plugin>.card.order, without switches), whose links take the place prefix window- or card-.
type sideList struct {
	order    string
	prefix   string
	plugin   string
	switches bool
}

// swapped is the order with the entries at a and b exchanged, which the order buttons write. The button of the first row (up) and of
// the last row (down) is disabled and never runs, so its value is the order unchanged, which keeps the index in range.
func swapped(list []any, a, b int) []any {
	next := slices.Clone(list)
	if a >= 0 && b >= 0 && a < len(next) && b < len(next) {
		next[a], next[b] = next[b], next[a]
	}
	return next
}
