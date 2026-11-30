package workbench_test

import (
	"math"
	"testing"
)

// The side of the page head holds the scope control and, in the project scope, the folder caption directly under it, with no space
// between them or under them, as the side of the web head and the design's .c-scope; the side therefore makes the head no taller than its
// title block (docs/spec/settings.md#page-head).
func TestTheScopeControlAndTheFolderStandWithoutSpaceInTheHead(t *testing.T) {
	f := newShell(t, acme())
	f.run("core.home.open-path", map[string]string{"path": "/work/alpha"})
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	plain := exposedNodeOf(f, "core.settings-tab.pane", "").Bounds
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	scoped := exposedNodeOf(f, "core.settings-tab.pane", "").Bounds
	if math.Abs(float64(scoped.Y-plain.Y)) > 0.5 {
		t.Errorf("the pane of a page with the scope control starts at %v, below the pane %v of a page without it", scoped.Y, plain.Y)
	}
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	scope := exposedNodeOf(f, "core.settings-tab.segmented", "scope").Bounds
	folder := exposedNodeOf(f, "core.settings-tab.folder", "").Bounds
	if gap := folder.Y - (scope.Y + scope.H); math.Abs(float64(gap)) > 0.5 {
		t.Errorf("the folder caption %+v starts %v below the scope control %+v, not directly under it", folder, gap, scope)
	}
}
