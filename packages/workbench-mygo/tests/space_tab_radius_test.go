package workbench_test

import "testing"

// The space tab is rounded on all four corners with the design radius of 5 points (docs/design/settings-projects-plugins.html, .ptab{border-radius:5px}).
func TestTheSpaceTabIsRoundedOnAllCornersAsTheDesign(t *testing.T) {
	f := openedShell(t)
	f.click("core.space-tab.add", "")
	id := f.host.projects[0]["spaces"].([]any)[0].(map[string]any)["id"].(string)
	node, ok := exposedNode(f.tester.ElementTree(), "core.space-tab", id)
	if !ok {
		t.Fatal("no element core.space-tab of the first space")
	}
	if want := [4]float32{5, 5, 5, 5}; node.Radius != want {
		t.Fatalf("the corner radius of the space tab is %v, want the design radius %v", node.Radius, want)
	}
}
