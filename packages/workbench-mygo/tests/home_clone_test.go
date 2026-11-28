package workbench_test

import "testing"

// A git address that matches no project shows the address and the button that clones it (docs/spec/projects.md#project-folder).
func TestTheHomeOffersTheCloneOfAGitAddressThatMatchesNoProject(t *testing.T) {
	f, _, _ := twoProjects(t)
	f.run("core.projects.browse", nil)
	f.run("core.home.search", map[string]string{"query": "https://example.com/acme/widget.git"})
	if !f.has("core.home.clone", "") || f.has("core.home.no-results", "") {
		t.Fatal("the git address query does not show the clone button")
	}
	f.click("core.home.clone", "")
	f.settle()
	if len(f.host.clones) != 1 || f.host.clones[0]["address"] != "https://example.com/acme/widget.git" {
		t.Fatalf("the clone button started %v, want one clone of the address", f.host.clones)
	}
}
