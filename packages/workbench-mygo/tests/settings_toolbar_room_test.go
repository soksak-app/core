package workbench_test

import "testing"

// The button of all updates stands after the free room of the toolbar of Installed, on the line of its filter, so the room is between the
// last filter choice and the button (docs/spec/settings.md#plugins).
func TestTheUpdateOfAllStandsAfterTheFreeRoomOfTheToolbar(t *testing.T) {
	f := installedFixture(t)
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
	f.settle()
	tree := f.tester.ElementTree()
	all, ok := exposedNode(tree, "core.settings-tab.plugins.update-all", "")
	if !ok {
		t.Fatalf("no button of all updates in %q", f.tester.Texts())
	}
	last, ok := exposedNode(tree, "core.settings-tab.filter", "filter:problems")
	if !ok {
		t.Fatalf("no filter choice problems in %q", f.tester.Texts())
	}
	if all.Bounds.X <= last.Bounds.X+last.Bounds.W {
		t.Fatalf("the button of all updates %v starts inside the filter that ends at %v, want the free room between them", all.Bounds, last.Bounds.X+last.Bounds.W)
	}
	if all.Bounds.Y+all.Bounds.H < last.Bounds.Y || all.Bounds.Y > last.Bounds.Y+last.Bounds.H {
		t.Fatalf("the button of all updates %v is not on the line of the filter %v", all.Bounds, last.Bounds)
	}
}
