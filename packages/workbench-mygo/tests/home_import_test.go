package workbench_test

import (
	"encoding/json"
	"testing"
)

// The project home has the button that focuses the search field for a Git repository address.
func TestTheHomeShowsTheImportButton(t *testing.T) {
	f := newShell(t, &storedHost{})
	f.settle()
	if !f.has("core.home.import", "") {
		t.Fatal("the project home has no import button")
	}
}

// core.home.clone asks for the destination folder, clones the address into <destination>/<name> and opens the clone as a project.
func TestTheCloneClonesIntoTheChosenFolderAndOpensIt(t *testing.T) {
	f := newShell(t, &storedHost{})
	f.settle()
	f.run("core.home.clone", map[string]string{"address": "https://example.com/acme/widget.git"})
	f.settle()
	if len(f.host.clones) != 1 || f.host.clones[0]["address"] != "https://example.com/acme/widget.git" || f.host.clones[0]["target"] != "/chosen/widget" {
		t.Fatalf("projectClone calls %v, want one clone of the address into /chosen/widget", f.host.clones)
	}
	for _, project := range f.host.projects {
		if project["root"] == "/chosen/widget" {
			return
		}
	}
	t.Fatalf("the clone was not added as a project; projects %v", f.host.projects)
}

// An empty address is refused before the folder is chosen and before any clone starts, and the reason goes through the error display.
func TestAnEmptyCloneAddressIsRefusedBeforeAClone(t *testing.T) {
	f := newShell(t, &storedHost{})
	f.settle()
	runRefused(f, "core.home.clone", map[string]string{"address": "  "})
	if len(f.host.clones) != 0 {
		t.Fatalf("a clone started for an empty address: %v", f.host.clones)
	}
	if !f.tester.HasText("the address is empty") {
		t.Fatalf("the refusal is not shown; texts %q", f.tester.Texts())
	}
	if errors := f.host.written("workbench.record.error"); len(errors) != 1 {
		t.Fatalf("the shell recorded %v, want the refusal once", errors)
	}
}

// A refusal of the host adds no project and shows the text of the host.
func TestAHostRefusedCloneAddsNothingAndShowsTheHostText(t *testing.T) {
	f := newShell(t, &storedHost{cloneRefused: errString("/chosen/widget already exists")})
	f.settle()
	runRefused(f, "core.home.clone", map[string]string{"address": "https://example.com/acme/widget.git"})
	for _, project := range f.host.projects {
		if project["root"] == "/chosen/widget" {
			t.Fatal("a refused clone was added as a project")
		}
	}
	if !f.tester.HasText("/chosen/widget already exists") {
		t.Fatalf("the host text is not shown; texts %q", f.tester.Texts())
	}
}

type errString string

func (e errString) Error() string { return string(e) }

// runRefused runs a command whose refusal is shown through the error display of the home, and draws the frames that show it.
func runRefused(f *shellFixture, name string, params any) {
	f.t.Helper()
	raw, err := json.Marshal(params)
	if err != nil {
		f.t.Fatal(err)
	}
	f.shell.Registry().RunLater(name, raw, func(_ any, err error) {
		if err != nil {
			f.t.Errorf("%s answered %v, want the refusal shown", name, err)
		}
	})
	f.pending.drain(f.t)
	f.tester.Frame()
	f.pending.drain(f.t)
	f.tester.Frame()
}
