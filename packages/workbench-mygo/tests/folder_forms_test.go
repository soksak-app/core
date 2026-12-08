package workbench_test

import (
	"reflect"
	"testing"
)

// The clone of a git address and the folder of core.home.add keep the form of the folder that the host gave, the POSIX form or the
// Windows form, whatever system runs the workbench (docs/spec/hosts.md#absolute-paths, docs/spec/projects.md#project-folder).
func TestTheCloneTargetAndTheNewFolderKeepTheFormOfTheChosenFolder(t *testing.T) {
	for chosen, target := range map[string]string{
		"/chosen":        "/chosen/widget",
		`C:\chosen`:      `C:\chosen\widget`,
		`C:\`:            `C:\widget`,
		"D:/chosen":      "D:/chosen/widget",
		`\\server\share`: `\\server\share\widget`,
	} {
		f := newShell(t, &storedHost{chosenFolder: chosen, cloneRefused: errString("the test host refuses the clone")})
		f.settle()
		runRefused(f, "core.home.clone", map[string]string{"address": "https://example.com/acme/widget.git"})
		want := []map[string]string{{"address": "https://example.com/acme/widget.git", "target": target}}
		if !reflect.DeepEqual(f.host.clones, want) {
			t.Errorf("the clone into %s ran %v, want %v", chosen, f.host.clones, want)
		}
	}
	for _, item := range []struct{ saved, parent, name string }{
		{"/work/beta", "/work", "beta"},
		{`C:\work\beta`, `C:\work`, "beta"},
		{`C:\beta`, `C:\`, "beta"},
		{"~/Work/beta", "~/Work", "beta"},
	} {
		f := newShell(t, &storedHost{savePath: item.saved})
		f.run("core.home.add", nil)
		want := []map[string]string{{"parent": item.parent, "name": item.name}}
		if !reflect.DeepEqual(f.host.creates, want) {
			t.Errorf("the add at %s created %v, want %v", item.saved, f.host.creates, want)
			continue
		}
		if len(f.host.projects) != 1 || f.host.projects[0]["title"] != item.name {
			t.Errorf("the add at %s stored %v, want one project with the title %s", item.saved, f.host.projects, item.name)
		}
	}
}
