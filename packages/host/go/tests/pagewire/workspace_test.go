package pagewire_test

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/soksak-app/core/packages/host/go/tests/pagewire"
)

// readCaseText writes a case file with the given text and reads it with the reader of the page-wire cases.
func readCaseText(t *testing.T, text string) (pagewire.Case, error) {
	t.Helper()
	file := filepath.Join(t.TempDir(), "case.json")
	if err := os.WriteFile(file, []byte(text), 0o600); err != nil {
		t.Fatal(err)
	}
	return pagewire.Read(file)
}

// workspaceCase is a case whose workspace member holds the given text, with one declared string variable root.
func workspaceCase(workspace string, projects string) string {
	members := `"variables": {"root": {"type": "string", "example": "/project", "source": "host"}}, "steps": []`
	if projects != "" {
		members = `"projects": ` + projects + `, ` + members
	}
	return `{"name": "workspace", "description": "d", "replay": true, "workspace": ` + workspace + `, ` + members + `}`
}

// TestTheWorkspaceMemberReadsItsStoredForms reads a workspace whose three documents are in their stored forms.
// contract: pagewire.workspace.reads-stored-forms
func TestTheWorkspaceMemberReadsItsStoredForms(t *testing.T) {
	text := workspaceCase(`{"settings": {"format": 1, "theme": "dark"}, "projects": {"format": 5, "projects": [{"id": "prj-one", "root": "$root", "spaces": [], "settings": {}}]}, "plugin-data": {"format": 1, "plugins": {}}}`, "")
	kase, err := readCaseText(t, text)
	if err != nil {
		t.Fatalf("read the workspace member: %v", err)
	}
	if kase.Workspace == nil || kase.Workspace.Settings["theme"] != "dark" {
		t.Fatalf("the workspace member is %+v, want the settings theme dark", kase.Workspace)
	}
}

// TestTheWorkspaceMemberRefusesAnotherFormat refuses a stored document whose format is not the format of its file.
// contract: pagewire.workspace.refuses-another-format
func TestTheWorkspaceMemberRefusesAnotherFormat(t *testing.T) {
	for name, workspace := range map[string]string{
		"settings":    `{"settings": {"format": 2}}`,
		"projects":    `{"projects": {"format": 4, "projects": []}}`,
		"plugin-data": `{"plugin-data": {"format": 2, "plugins": {}}}`,
	} {
		_, err := readCaseText(t, workspaceCase(workspace, ""))
		if err == nil || !strings.Contains(err.Error(), "format") {
			t.Fatalf("%s: the reader gave %v, want a refusal that names the format", name, err)
		}
	}
}

// TestTheWorkspaceMemberRefusesAnUnknownMember refuses a member other than settings, projects and plugin-data.
// contract: pagewire.workspace.refuses-unknown-member
func TestTheWorkspaceMemberRefusesAnUnknownMember(t *testing.T) {
	_, err := readCaseText(t, workspaceCase(`{"common": {"format": 1}}`, ""))
	if err == nil {
		t.Fatal("the reader accepted the member common of the workspace")
	}
}

// TestTheWorkspaceProjectRootMustBeAStringVariable refuses a project root that names no declared string variable.
// contract: pagewire.workspace.project-root-is-string-variable
func TestTheWorkspaceProjectRootMustBeAStringVariable(t *testing.T) {
	text := workspaceCase(`{"projects": {"format": 5, "projects": [{"id": "prj-one", "root": "$missing"}]}}`, "")
	if _, err := readCaseText(t, text); err == nil || !strings.Contains(err.Error(), "$missing") {
		t.Fatalf("the reader gave %v, want a refusal that names $missing", err)
	}
}

// TestTheWorkspaceAndTheProjectsMemberRefuseBoth refuses a case that names the registry twice.
// contract: pagewire.workspace.refuses-both-registries
func TestTheWorkspaceAndTheProjectsMemberRefuseBoth(t *testing.T) {
	text := workspaceCase(`{"projects": {"format": 5, "projects": [{"id": "prj-one", "root": "$root"}]}}`,
		`[{"id": "prj-one", "root": "$root", "files": {}}]`)
	if _, err := readCaseText(t, text); err == nil {
		t.Fatal("the reader accepted a case with both the projects member and the workspace projects")
	}
}

// workspaceChangeCase is a case with one change step of the workspace state, whose value is the given text.
func workspaceChangeCase(value string) string {
	return `{"name": "change", "description": "d", "replay": true, "window": true, "steps": [{"change": {"state": "workspace", "value": ` + value + `}}]}`
}

// contract: pagewire.workspace.change-holds-stored-form
func TestTheWorkspaceChangeHoldsTheStoredFormOfItsFile(t *testing.T) {
	_, err := readCaseText(t, workspaceChangeCase(`{"settings": {"format": 2}}`))
	if err == nil || !strings.Contains(err.Error(), "format") {
		t.Fatalf("the reader accepted a workspace change with settings format 2, or named no format: %v", err)
	}
}

// contract: pagewire.window.workspace-change-only
func TestTheWindowMatcherAcceptsAWorkspaceChangeAndNoOtherChange(t *testing.T) {
	kase, err := readCaseText(t, workspaceChangeCase(`{"settings": {"format": 1}}`))
	if err != nil {
		t.Fatal(err)
	}
	if _, err := pagewire.NewWindowMatcher(nil, kase); err != nil {
		t.Fatalf("the window producer refused a workspace change: %v", err)
	}
	other, err := readCaseText(t, `{"name": "change", "description": "d", "replay": false, "reason": "r", "steps": [{"change": {"state": "textSize", "value": 1.2}}]}`)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := pagewire.NewWindowMatcher(nil, other); err == nil {
		t.Fatal("the window producer accepted a textSize change, which the window run does not write")
	}
}

// projectFilesCase is a case with the projectFiles member of the given text and one declared string variable root.
func projectFilesCase(files string) string {
	return `{"name": "files", "description": "d", "replay": true, "window": true, "workspace": {"projectFiles": ` + files + `}, "variables": {"root": {"type": "string", "example": "/work/a", "source": "host"}}, "steps": []}`
}

// contract: pagewire.workspace.project-files-hold-text
func TestTheWorkspaceProjectFilesHoldTheStoredTextOfEachRoot(t *testing.T) {
	kase, err := readCaseText(t, projectFilesCase(`{"$root": {".soksak/settings.json": "{\"format\": 2}"}}`))
	if err != nil {
		t.Fatalf("the reader refused a project file of stored text: %v", err)
	}
	if kase.Workspace == nil || kase.Workspace.ProjectFiles["$root"][".soksak/settings.json"] != `{"format": 2}` {
		t.Fatalf("the reader lost the stored text of the project file: %+v", kase.Workspace)
	}
}

// contract: pagewire.workspace.project-files-refuse-leaving-path
func TestTheWorkspaceProjectFilesRefuseAPathThatLeavesTheRoot(t *testing.T) {
	_, err := readCaseText(t, projectFilesCase(`{"$root": {"../escape.json": "{}"}}`))
	if err == nil || !strings.Contains(err.Error(), "../escape.json") {
		t.Fatalf("the reader accepted a path that leaves the root, or did not name it: %v", err)
	}
}

// contract: pagewire.workspace.project-files-root-is-variable
func TestTheWorkspaceProjectFilesNameADeclaredStringVariable(t *testing.T) {
	_, err := readCaseText(t, projectFilesCase(`{"$missing": {".soksak/settings.json": "{}"}}`))
	if err == nil || !strings.Contains(err.Error(), "$missing") {
		t.Fatalf("the reader accepted a root that names no declared string variable, or did not name it: %v", err)
	}
}

// contract: pagewire.workspace.project-files-hold-text-not-object
func TestTheWorkspaceProjectFilesHoldTextNotAnObject(t *testing.T) {
	_, err := readCaseText(t, projectFilesCase(`{"$root": {".soksak/settings.json": {"format": 1}}}`))
	if err == nil || !strings.Contains(err.Error(), "projectFiles") {
		t.Fatalf("the reader accepted an object as the stored text of a project file: %v", err)
	}
}
