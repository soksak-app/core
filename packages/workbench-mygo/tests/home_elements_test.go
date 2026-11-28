package workbench_test

import "testing"

// The project home shows the button core.home.open-folder, and its status line shows the elements core.home.status.projects,
// core.home.status.open and core.home.status.plugins and the button core.home.status.new (docs/spec/projects.md#project-home,
// docs/spec/external-sidebars.md#status-bar).
func TestTheHomeShowsItsFolderButtonAndStatusElements(t *testing.T) {
	f, _, _ := twoProjects(t)
	f.run("core.projects.browse", nil)
	f.settle()
	for _, name := range []string{"core.home.open-folder", "core.home.status.projects", "core.home.status.open", "core.home.status.plugins", "core.home.status.new"} {
		if !f.has(name, "") {
			t.Fatalf("the project home shows no element %s", name)
		}
	}
}
