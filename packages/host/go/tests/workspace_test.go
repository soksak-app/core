package host_test

import (
	"encoding/json"
	"math"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"sync"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
)

// directoryIdentity returns the identity that the platform gives the directory at root, which a stored project of that root holds.
func directoryIdentity(t *testing.T, root string) string {
	t.Helper()
	folder, err := host.ResolveProjectFolder(root)
	if err != nil {
		t.Fatal(err)
	}
	return folder.Identity
}

// contract: workspace.settings.records-each-change
func TestEachSettingsChangeIsRecordedWithItsKeys(t *testing.T) {
	root := t.TempDir()
	config := t.TempDir()
	log := support.StartWriter(t, config)
	store := host.NewWorkspace(config)
	for _, req := range []host.WorkspaceRequest{
		{Kind: "add", Project: host.Record{"id": "prj-test", "root": root, "identity": directoryIdentity(t, root)}},
		{Kind: "settings", Patch: host.Record{"mode": "light", "gap": 6}},
		{Kind: "settings", Remove: []string{"gap", "missing"}},
		{Kind: "settings", ID: "prj-test", Patch: host.Record{"gap": 12}},
	} {
		if _, err := store.Apply(req); err != nil {
			t.Fatal(err)
		}
	}
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	var seen []string
	for _, event := range support.ReadEvents(t, support.EventLogPath(t, config)) {
		if event["event"] != "host.workspace.settings" {
			continue
		}
		fields := event["fields"].(map[string]any)
		seen = append(seen, fields["scope"].(string)+" set="+fields["set"].(string)+" removed="+fields["removed"].(string))
	}
	want := []string{"common set=gap,mode removed=", "common set= removed=gap", "prj-test set=gap removed="}
	if !slices.Equal(seen, want) {
		t.Fatalf("host.workspace.settings events = %q, want %q", seen, want)
	}
}

// contract: workspace.config-dir.creates-requested-path, workspace.config-dir.rejects-empty-path, workspace.config-dir.rejects-path-under-file
func TestNewConfigDirectoryPreservesRequestedPath(t *testing.T) {
	root := t.TempDir()
	path := filepath.Join(root, "new", "configuration")
	got, err := host.PrepareConfigDirectory(path)
	if err != nil {
		t.Fatal(err)
	}
	want, err := filepath.EvalSymlinks(path)
	if err != nil || got != want {
		t.Fatalf("canonical directory = %q, want %q: %v", got, want, err)
	}
	info, err := os.Stat(got)
	if err != nil || !info.IsDir() {
		t.Fatalf("configuration directory was not created: %v", err)
	}
	if _, err := host.PrepareConfigDirectory(""); err == nil {
		t.Fatal("empty configuration path was accepted")
	}
	file := filepath.Join(root, "file")
	if err := os.WriteFile(file, []byte("unchanged"), 0o600); err != nil {
		t.Fatal(err)
	}
	if _, err := host.PrepareConfigDirectory(filepath.Join(file, "config")); err == nil {
		t.Fatal("a file was treated as a configuration directory")
	}
}

// contract: workspace.config-dir.creates-owner-only
func TestCreatedConfigDirectoryIsOwnerOnlyAndAnExistingOneKeepsItsMode(t *testing.T) {
	root := t.TempDir()
	created, err := host.PrepareConfigDirectory(filepath.Join(root, "created"))
	if err != nil {
		t.Fatal(err)
	}
	if info, err := os.Stat(created); err != nil || info.Mode().Perm() != 0o700 {
		t.Fatalf("created configuration directory mode: %v %v", info.Mode().Perm(), err)
	}
	existing := filepath.Join(root, "existing")
	if err := os.Mkdir(existing, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.Chmod(existing, 0o755); err != nil {
		t.Fatal(err)
	}
	kept, err := host.PrepareConfigDirectory(existing)
	if err != nil {
		t.Fatal(err)
	}
	if info, err := os.Stat(kept); err != nil || info.Mode().Perm() != 0o755 {
		t.Fatalf("existing configuration directory mode changed: %v %v", info.Mode().Perm(), err)
	}
}

// contract: workspace.settings.project-file-holds-only-overrides, workspace.settings.persist-across-reopen, workspace.settings.reset-removes-override, workspace.settings.rejects-project-opening-override, workspace.settings.invalid-common-file-not-overwritten
func TestSettingsFilesAndInheritance(t *testing.T) {
	root := t.TempDir()
	config := t.TempDir()
	store := host.NewWorkspace(config)
	apply := func(req host.WorkspaceRequest) any {
		t.Helper()
		result, err := store.Apply(req)
		if err != nil {
			t.Fatal(err)
		}
		return result
	}
	apply(host.WorkspaceRequest{Kind: "add", Project: host.Record{"id": "prj-test", "root": root, "identity": directoryIdentity(t, root)}})
	apply(host.WorkspaceRequest{Kind: "settings", Patch: host.Record{"mode": "light", "gap": 6, "projectOpening": "windows"}})
	apply(host.WorkspaceRequest{Kind: "settings", ID: "prj-test", Patch: host.Record{"gap": 12}})
	var project host.Record
	if err := readJSON(t, filepath.Join(root, ".soksak", "settings.json"), &project); err != nil {
		t.Fatal(err)
	}
	// The file holds its overrides and the format member of the current form (docs/spec/installation.md#stored-data-formats).
	if len(project) != 2 || project["gap"] != float64(12) || project["format"] != float64(1) {
		t.Fatalf("project file includes inherited settings: %v", project)
	}
	reopened := host.NewWorkspace(config)
	snapshot, err := reopened.Apply(host.WorkspaceRequest{Kind: "snapshot"})
	if err != nil {
		t.Fatal(err)
	}
	got := snapshot.(host.Record)
	if got["common"].(host.Record)["mode"] != "light" || got["projects"].([]host.Record)[0]["settings"].(host.Record)["gap"] != float64(12) {
		t.Fatalf("settings did not survive reopening: %v", got)
	}
	apply(host.WorkspaceRequest{Kind: "settings", ID: "prj-test", Remove: []string{"gap"}})
	project = nil
	if err := readJSON(t, filepath.Join(root, ".soksak", "settings.json"), &project); err != nil {
		t.Fatal(err)
	}
	// The format carrier remains after the override is removed.
	if len(project) != 1 || project["format"] != float64(1) {
		t.Fatalf("reset did not remove the override: %v", project)
	}
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "settings", ID: "prj-test", Patch: host.Record{"projectOpening": "tabs"}}); err == nil {
		t.Fatal("project opening policy accepted a folder override")
	}
	if err := os.WriteFile(filepath.Join(config, "settings.json"), []byte("null"), 0600); err != nil {
		t.Fatal(err)
	}
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "settings", Patch: host.Record{"gap": 2}}); err == nil {
		t.Fatal("invalid settings were overwritten")
	}
	data, _ := os.ReadFile(filepath.Join(config, "settings.json"))
	if string(data) != "null" {
		t.Fatal("invalid file was changed")
	}
}

// contract: workspace.settings.concurrent-patches-preserved, workspace.projects.move-reorders, workspace.projects.remove-keeps-remaining-order
func TestConcurrentSettingsAndProjectOrder(t *testing.T) {
	store := host.NewWorkspace(t.TempDir())
	for _, id := range []string{"first", "second", "third"} {
		root := t.TempDir()
		if _, err := store.Apply(host.WorkspaceRequest{Kind: "add", Project: host.Record{"id": id, "identity": directoryIdentity(t, root), "root": root}}); err != nil {
			t.Fatal(err)
		}
	}
	var calls sync.WaitGroup
	for _, key := range []string{"mode", "theme", "rail"} {
		calls.Add(1)
		go func(key string) {
			defer calls.Done()
			if _, err := store.Apply(host.WorkspaceRequest{Kind: "settings", Patch: host.Record{key: key}}); err != nil {
				t.Error(err)
			}
		}(key)
	}
	calls.Wait()
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "move", ID: "third", Delta: ptr(-2)}); err != nil {
		t.Fatal(err)
	}
	snapshot, err := store.Apply(host.WorkspaceRequest{Kind: "snapshot"})
	if err != nil {
		t.Fatal(err)
	}
	got := snapshot.(host.Record)
	if len(got["common"].(host.Record)) != 3 {
		t.Fatal("concurrent updates lost settings")
	}
	projects := got["projects"].([]host.Record)
	if projects[0]["id"] != "third" {
		t.Fatal("saved project order is incorrect")
	}
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "remove", ID: "third"}); err != nil {
		t.Fatal(err)
	}
	snapshot, _ = store.Apply(host.WorkspaceRequest{Kind: "snapshot"})
	if snapshot.(host.Record)["projects"].([]host.Record)[0]["id"] != "first" {
		t.Fatal("first remaining project is incorrect")
	}
}

// contract: workspace.folder.aliases-share-identity, workspace.folder.rejects-file
func TestFolderIdentity(t *testing.T) {
	root := t.TempDir()
	link := filepath.Join(t.TempDir(), "alias")
	if err := os.Symlink(root, link); err != nil {
		t.Fatal(err)
	}
	first, err := host.ResolveProjectFolder(root)
	if err != nil {
		t.Fatal(err)
	}
	alias, err := host.ResolveProjectFolder(filepath.Join(link, "."))
	if err != nil {
		t.Fatal(err)
	}
	if first != alias {
		t.Fatalf("directory alias differs: %v %v", first, alias)
	}
	file := filepath.Join(root, "file")
	if err := os.WriteFile(file, []byte("x"), 0600); err != nil {
		t.Fatal(err)
	}
	if _, err := host.ResolveProjectFolder(file); err == nil {
		t.Fatal("a file was accepted as a project directory")
	}
}

// contract: workspace.folder.replaced-directory-changes-identity
func TestReplacedDirectoryIdentity(t *testing.T) {
	parent := t.TempDir()
	root := filepath.Join(parent, "project")
	if err := os.Mkdir(root, 0700); err != nil {
		t.Fatal(err)
	}
	first, err := host.ResolveProjectFolder(root)
	if err != nil {
		t.Fatal(err)
	}
	again, err := host.ResolveProjectFolder(root)
	if err != nil {
		t.Fatal(err)
	}
	if first.Identity != again.Identity {
		t.Fatalf("an unchanged directory changed its identity: %s %s", first.Identity, again.Identity)
	}
	// The earlier directory stays under another name, so the system cannot give its inode to the new one.
	if err := os.Rename(root, filepath.Join(parent, "earlier")); err != nil {
		t.Fatal(err)
	}
	if err := os.Mkdir(root, 0700); err != nil {
		t.Fatal(err)
	}
	replaced, err := host.ResolveProjectFolder(root)
	if err != nil {
		t.Fatal(err)
	}
	if replaced.Root != first.Root || replaced.Identity == first.Identity {
		t.Fatalf("a copy at the same root kept the identity of the earlier directory: %v %v", first, replaced)
	}
}

// readJSON reads the JSON object of path into into.
func readJSON(t *testing.T, path string, into *host.Record) error {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		return err
	}
	return json.Unmarshal(data, into)
}

// contract: workspace.projects.plugin-data-patched
func TestAProjectPatchStoresPluginDataAndRejectsUnknownFields(t *testing.T) {
	config := t.TempDir()
	root := t.TempDir()
	store := host.NewWorkspace(config)
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "add", Project: host.Record{"id": "prj-test", "root": root, "identity": directoryIdentity(t, root)}}); err != nil {
		t.Fatal(err)
	}
	plugins := map[string]any{"probe": map[string]any{"marks": []any{"a.txt"}}}
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "patch", ID: "prj-test", Patch: host.Record{"plugins": plugins}}); err != nil {
		t.Fatalf("plugins patch: %v", err)
	}
	snapshot, err := host.NewWorkspace(config).Apply(host.WorkspaceRequest{Kind: "snapshot"})
	if err != nil {
		t.Fatal(err)
	}
	encoded, _ := json.Marshal(snapshot)
	var read struct {
		Projects []map[string]any `json:"projects"`
	}
	if err := json.Unmarshal(encoded, &read); err != nil || len(read.Projects) != 1 {
		t.Fatalf("snapshot %s: %v", encoded, err)
	}
	if got, _ := json.Marshal(read.Projects[0]["plugins"]); string(got) != `{"probe":{"marks":["a.txt"]}}` {
		t.Fatalf("stored plugins = %s", got)
	}
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "patch", ID: "prj-test", Patch: host.Record{"other": 1}}); err == nil {
		t.Fatal("an unknown project field was accepted")
	}
}

// storedProbe returns the text of the array values of the plugin data probe of the project prj-test in projects.json after a patch
// stores probe as those values, without the spaces and the line ends of its indent.
func storedProbe(t *testing.T, probe []any) string {
	t.Helper()
	config := t.TempDir()
	root := t.TempDir()
	store := host.NewWorkspace(config)
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "add", Project: host.Record{"id": "prj-test", "root": root, "identity": directoryIdentity(t, root)}}); err != nil {
		t.Fatal(err)
	}
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "patch", ID: "prj-test", Patch: host.Record{"plugins": map[string]any{"probe": map[string]any{"values": probe}}}}); err != nil {
		t.Fatalf("plugins patch: %v", err)
	}
	text, err := os.ReadFile(filepath.Join(config, "projects.json"))
	if err != nil {
		t.Fatal(err)
	}
	_, rest, found := strings.Cut(string(text), `"values": [`)
	held, _, closed := strings.Cut(rest, "]")
	if !found || !closed {
		t.Fatalf("projects.json holds no probe: %s", text)
	}
	return strings.NewReplacer(" ", "", "\n", "").Replace(held)
}

// contract: workspace.stored.whole-numbers
func TestAStoredFileWritesAWholeNumberWithoutAFraction(t *testing.T) {
	if got := storedProbe(t, []any{240.0, 0.5, 3}); got != "240,0.5,3" {
		t.Fatalf("stored probe = %s", got)
	}
}

// contract: workspace.stored.text-of-json-stringify
func TestAStoredFileWritesItsTextsAndNumbersAsJSONStringify(t *testing.T) {
	want := "\"<a&b>\u2028\u2029\",0"
	if got := storedProbe(t, []any{"<a&b>\u2028\u2029", math.Copysign(0, -1)}); got != want {
		t.Fatalf("stored probe = %s, want %s", got, want)
	}
}

// contract: workspace.stored.member-order
func TestAStoredFileWritesTheMembersInTheOrderOfTheirNames(t *testing.T) {
	config := t.TempDir()
	root := t.TempDir()
	store := host.NewWorkspace(config)
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "add", Project: host.Record{"id": "prj-test", "root": root, "identity": directoryIdentity(t, root)}}); err != nil {
		t.Fatal(err)
	}
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "patch", ID: "prj-test", Patch: host.Record{"plugins": map[string]any{"probe": map[string]any{"zeta": 1.0, "alpha": 2.0}}}}); err != nil {
		t.Fatalf("plugins patch: %v", err)
	}
	text, err := os.ReadFile(filepath.Join(config, "projects.json"))
	if err != nil {
		t.Fatal(err)
	}
	alpha, zeta := strings.Index(string(text), `"alpha"`), strings.Index(string(text), `"zeta"`)
	if alpha < 0 || zeta < 0 || alpha > zeta {
		t.Fatalf("projects.json = %s", text)
	}
}

// contract: workspace.folder.messages
func TestFolderMessages(t *testing.T) {
	root := t.TempDir()
	missing := filepath.Join(root, "gone", "child")
	if _, err := host.ResolveProjectFolder(missing); err == nil || err.Error() != "project directory does not exist: "+missing {
		t.Fatalf("missing directory error: %v", err)
	}
	file := filepath.Join(root, "file")
	if err := os.WriteFile(file, []byte("x"), 0600); err != nil {
		t.Fatal(err)
	}
	resolved, err := filepath.EvalSymlinks(file)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := host.ResolveProjectFolder(file); err == nil || err.Error() != "not a project directory: "+resolved {
		t.Fatalf("file error: %v", err)
	}
	closed := filepath.Join(root, "closed")
	if err := os.Mkdir(closed, 0700); err != nil {
		t.Fatal(err)
	}
	if err := os.Chmod(closed, 0); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := os.Chmod(closed, 0700); err != nil {
			t.Error(err)
		}
	})
	inside := filepath.Join(closed, "child")
	// A process of uid 0 passes the mode, so the read runs bound by the file permission bits.
	var readError error
	if err := testplatform.WithFilePermissions(func() { _, readError = host.ResolveProjectFolder(inside) }); err != nil {
		t.Fatal(err)
	}
	if readError == nil || readError.Error() != "project directory is not readable: "+inside {
		t.Fatalf("unreadable directory error: %v", readError)
	}
}

// contract: workspace.projects.move-requires-delta
func TestMoveWithoutDeltaIsRefused(t *testing.T) {
	store := host.NewWorkspace(t.TempDir())
	root := t.TempDir()
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "add", Project: host.Record{"id": "first", "identity": directoryIdentity(t, root), "root": root}}); err != nil {
		t.Fatal(err)
	}
	for _, raw := range []string{`{"kind":"move","id":"first"}`, `{"kind":"move","id":"first","delta":null}`} {
		var request host.WorkspaceRequest
		if err := json.Unmarshal([]byte(raw), &request); err != nil {
			t.Fatal(err)
		}
		if _, err := store.Apply(request); err == nil || err.Error() != "move delta is missing" {
			t.Errorf("%s = %v", raw, err)
		}
	}
}

func ptr(n int) *int { return &n }

// globalCases are the global keys, each with a value and the text of that value in a settings file.
var globalCases = []struct {
	key   string
	value any
	file  string
}{
	{"autoDismissProblemToasts", true, `true`},
	{"language", "ko", `"ko"`},
	{"memorySaver", false, `false`},
	{"memorySaverDelay", 30, `30`},
	{"noticeCenterStyle", "popover", `"popover"`},
	{"problemToastDismissSeconds", 5, `5`},
	{"projectOpening", "tabs", `"tabs"`},
	{"projectsFolder", "~/Work", `"~/Work"`},
	{"quietToasts", false, `false`},
	{"sidebarMaxWidth", 400, `400`},
	{"sidebarMinWidth", 120, `120`},
	{"sidebarWidth", 240, `240`},
	{"textSize", 1.5, `1.5`},
	{"toastStyle", "card", `"card"`},
	{"viewProcess", "view", `"view"`},
}

// contract: workspace.settings.rejects-project-global-keys
func TestProjectGlobalKeysAreRejected(t *testing.T) {
	for _, c := range globalCases {
		root := t.TempDir()
		store := host.NewWorkspace(t.TempDir())
		if _, err := store.Apply(host.WorkspaceRequest{Kind: "add", Project: host.Record{"id": "prj-test", "root": root, "identity": directoryIdentity(t, root)}}); err != nil {
			t.Fatal(err)
		}
		_, err := store.Apply(host.WorkspaceRequest{Kind: "settings", ID: "prj-test", Patch: host.Record{c.key: c.value}})
		if want := c.key + " is global"; err == nil || err.Error() != want {
			t.Errorf("a project %s write returned %v, want %q", c.key, err, want)
		}
		path := filepath.Join(root, ".soksak", "settings.json")
		if err := os.MkdirAll(filepath.Dir(path), 0o700); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(path, []byte(`{"format":1,"`+c.key+`":`+c.file+`}`), 0o600); err != nil {
			t.Fatal(err)
		}
		snapshot, err := store.Apply(host.WorkspaceRequest{Kind: "snapshot"})
		if err != nil {
			t.Fatalf("the snapshot failed: %v", err)
		}
		project := snapshot.(host.Record)["projects"].([]host.Record)[0]
		if want := path + ": " + c.key + " is global"; project["settingsError"] != want {
			t.Errorf("a project settings file with %s reported %v, want %q", c.key, project["settingsError"], want)
		}
	}
}

// contract: workspace.settings.global-keys-are-the-declared-list
func TestGlobalKeysAreTheDeclaredList(t *testing.T) {
	data, err := os.ReadFile(filepath.Join("..", "src", "workbench.json"))
	if err != nil {
		t.Fatal(err)
	}
	var declaration struct {
		Settings      map[string]any `json:"settings"`
		SettingsPages []struct {
			Sections []struct {
				Items []struct {
					Key   string `json:"key"`
					Scope string `json:"scope"`
				} `json:"items"`
			} `json:"sections"`
		} `json:"settingsPages"`
	}
	if err := json.Unmarshal(data, &declaration); err != nil {
		t.Fatal(err)
	}
	if _, has := declaration.Settings["global"]; has {
		t.Fatal("workbench.json lists settings.global, which the global keys of the items replace")
	}
	var declared []string
	for _, page := range declaration.SettingsPages {
		for _, section := range page.Sections {
			for _, item := range section.Items {
				if item.Scope == "global" {
					declared = append(declared, item.Key)
				}
			}
		}
	}
	if len(declared) == 0 {
		t.Fatal("workbench.json declares no item with scope global")
	}
	if got := host.GlobalKeys(); !reflect.DeepEqual(got, declared) {
		t.Errorf("the host refuses %v, the items with scope global of workbench.json are %v", got, declared)
	}
	cases := make([]string, 0, len(globalCases))
	for _, c := range globalCases {
		cases = append(cases, c.key)
	}
	if !reflect.DeepEqual(cases, slices.Sorted(slices.Values(declared))) {
		t.Errorf("the refusal test covers %v, workbench.json declares %v", cases, declared)
	}
}

// relativeProjectsFolders are values of projectsFolder that are neither an absolute path nor a path that starts with ~/.
var relativeProjectsFolders = []struct {
	value any
	text  string
}{{"", `""`}, {"Projects", `"Projects"`}, {"projects/work", `"projects/work"`}, {"~", `"~"`}, {"~user/work", `"~user/work"`}, {3, `3`}}

// contract: workspace.settings.refuses-relative-projects-folder
func TestARelativeProjectsFolderIsRefused(t *testing.T) {
	directory := t.TempDir()
	store := host.NewWorkspace(directory)
	path := filepath.Join(directory, "settings.json")
	for _, c := range relativeProjectsFolders {
		_, err := store.Apply(host.WorkspaceRequest{Kind: "settings", Patch: host.Record{"projectsFolder": c.value}})
		if want := "Invalid setting projectsFolder: " + c.text + " is not an absolute path or a path that starts with ~/"; err == nil || err.Error() != want {
			t.Errorf("a projectsFolder write of %s returned %v, want %q", c.text, err, want)
		}
		if _, err := os.Stat(path); !os.IsNotExist(err) {
			t.Fatalf("a refused projectsFolder write of %s wrote settings.json: %v", c.text, err)
		}
	}
	for _, value := range []string{"/work/base", "~/Work"} {
		if _, err := store.Apply(host.WorkspaceRequest{Kind: "settings", Patch: host.Record{"projectsFolder": value}}); err != nil {
			t.Errorf("a projectsFolder write of %s returned %v", value, err)
		}
	}
	snapshot, err := store.Apply(host.WorkspaceRequest{Kind: "snapshot"})
	if err != nil {
		t.Fatal(err)
	}
	if got := snapshot.(host.Record)["common"].(host.Record)["projectsFolder"]; got != "~/Work" {
		t.Errorf("the settings file holds projectsFolder %v, want ~/Work", got)
	}
	for _, c := range relativeProjectsFolders {
		if err := os.WriteFile(path, []byte(`{"format":1,"projectsFolder":`+c.text+`}`), 0o600); err != nil {
			t.Fatal(err)
		}
		snapshot, err := store.Apply(host.WorkspaceRequest{Kind: "snapshot"})
		if err != nil {
			t.Fatal(err)
		}
		if want := path + ": Invalid setting projectsFolder: " + c.text + " is not an absolute path or a path that starts with ~/"; snapshot.(host.Record)["settingsError"] != want {
			t.Errorf("a settings file with projectsFolder %s reported %v, want %q", c.text, snapshot.(host.Record)["settingsError"], want)
		}
	}
}

// contract: workspace.settings.refuses-project-file-at-its-project
func TestARefusedProjectSettingsFileIsReportedAtItsProject(t *testing.T) {
	refusedRoot, keptRoot := t.TempDir(), t.TempDir()
	store := host.NewWorkspace(t.TempDir())
	for _, project := range []host.Record{{"id": "prj-refused", "root": refusedRoot, "identity": directoryIdentity(t, refusedRoot)}, {"id": "prj-kept", "root": keptRoot, "identity": directoryIdentity(t, keptRoot)}} {
		if _, err := store.Apply(host.WorkspaceRequest{Kind: "add", Project: project}); err != nil {
			t.Fatal(err)
		}
	}
	refused := filepath.Join(refusedRoot, ".soksak", "settings.json")
	kept := filepath.Join(keptRoot, ".soksak", "settings.json")
	for file, text := range map[string]string{refused: `{"gap":5}`, kept: `{"format":1,"gap":7}`} {
		if err := os.MkdirAll(filepath.Dir(file), 0o700); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte(text), 0o600); err != nil {
			t.Fatal(err)
		}
	}
	snapshot, err := store.Apply(host.WorkspaceRequest{Kind: "snapshot"})
	if err != nil {
		t.Fatalf("the snapshot failed: %v", err)
	}
	projects := map[string]host.Record{}
	for _, project := range snapshot.(host.Record)["projects"].([]host.Record) {
		projects[project["id"].(string)] = project
	}
	// The refused file is reported at its project without settings, and the other project keeps its settings.
	want := host.Record{"id": "prj-refused", "root": refusedRoot, "identity": directoryIdentity(t, refusedRoot), "settingsError": refused + ": settings.json: format must be 1"}
	if got, _ := json.Marshal(projects["prj-refused"]); string(got) != string(must(json.Marshal(want))) {
		t.Fatalf("refused project = %s", got)
	}
	if got, _ := json.Marshal(projects["prj-kept"]["settings"]); string(got) != `{"gap":7}` {
		t.Fatalf("kept project settings = %s", got)
	}
	if _, has := projects["prj-kept"]["settingsError"]; has {
		t.Fatalf("kept project reported %v", projects["prj-kept"]["settingsError"])
	}
}

func must(data []byte, err error) []byte {
	if err != nil {
		panic(err)
	}
	return data
}

// contract: workspace.tab-state.put-keeps-other-entries
func TestTabStatePutKeepsOtherEntries(t *testing.T) {
	config := t.TempDir()
	first := host.NewWorkspace(config)
	second := host.NewWorkspace(config)
	missing, err := first.Apply(host.WorkspaceRequest{Kind: "tabState"})
	if err != nil || missing != nil {
		t.Fatalf("a missing tab-state.json read %v, %v, want nil", missing, err)
	}
	written, err := first.Apply(host.WorkspaceRequest{Kind: "tabStatePut", Tab: "tab-a", Entry: host.Record{"kept": true}})
	if err != nil {
		t.Fatal(err)
	}
	if written.(int) <= 0 {
		t.Fatalf("a tab state put returned %v bytes", written)
	}
	if _, err := second.Apply(host.WorkspaceRequest{Kind: "tabStatePut", Tab: "tab-b", Entry: host.Record{"label": "b", "state": map[string]any{"format": 1, "value": map[string]any{"x": 1}}}}); err != nil {
		t.Fatal(err)
	}
	document, err := first.Apply(host.WorkspaceRequest{Kind: "tabState"})
	if err != nil {
		t.Fatal(err)
	}
	tabs := document.(host.Record)["tabs"].(map[string]any)
	if document.(host.Record)["format"] != float64(1) || len(tabs) != 2 || tabs["tab-a"].(map[string]any)["kept"] != true || tabs["tab-b"].(map[string]any)["label"] != "b" {
		t.Fatalf("two puts of different tabs stored %v", document)
	}
	last, err := second.Apply(host.WorkspaceRequest{Kind: "tabStatePut", Tab: "tab-a"})
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(config, "tab-state.json")
	if info, err := os.Stat(path); err != nil || int64(last.(int)) != info.Size() {
		t.Fatalf("a removal returned %v bytes for the file %v (%v)", last, info, err)
	}
	document, _ = first.Apply(host.WorkspaceRequest{Kind: "tabState"})
	if tabs := document.(host.Record)["tabs"].(map[string]any); len(tabs) != 1 || tabs["tab-b"] == nil {
		t.Fatalf("a null entry left %v", document)
	}
}

// contract: workspace.tab-session.put-rewrites-own-file
func TestTabSessionPutRewritesOnlyItsOwnFile(t *testing.T) {
	config := t.TempDir()
	store := host.NewWorkspace(config)
	apply := func(req host.WorkspaceRequest) any {
		t.Helper()
		result, err := store.Apply(req)
		if err != nil {
			t.Fatal(err)
		}
		return result
	}
	if missing := apply(host.WorkspaceRequest{Kind: "tabSession", Tab: "tab-a"}); missing != nil {
		t.Fatalf("a missing session file read %v, want nil", missing)
	}
	if tabs := apply(host.WorkspaceRequest{Kind: "tabSessions"}).([]string); len(tabs) != 0 {
		t.Fatalf("an absent directory listed %v", tabs)
	}
	apply(host.WorkspaceRequest{Kind: "tabStatePut", Tab: "tab-a", Entry: host.Record{"kept": true}})
	state, _ := os.ReadFile(filepath.Join(config, "tab-state.json"))
	written := apply(host.WorkspaceRequest{Kind: "tabSessionPut", Tab: "tab-a", Regions: host.Record{"page": map[string]any{"session": "AAAA"}}})
	apply(host.WorkspaceRequest{Kind: "tabSessionPut", Tab: "tab-b", Regions: host.Record{"page": map[string]any{"session": "BBBB"}}})
	path := filepath.Join(config, "tab-sessions", "tab-a.json")
	otherPath := filepath.Join(config, "tab-sessions", "tab-b.json")
	other, _ := os.ReadFile(otherPath)
	if info, err := os.Stat(path); err != nil || int64(written.(int)) != info.Size() {
		t.Fatalf("a session put returned %v bytes for the file %v (%v)", written, info, err)
	}
	apply(host.WorkspaceRequest{Kind: "tabSessionPut", Tab: "tab-a", Regions: host.Record{"page": map[string]any{"session": "CCCC"}, "side": map[string]any{"session": "DDDD"}}})
	document := apply(host.WorkspaceRequest{Kind: "tabSession", Tab: "tab-a"}).(host.Record)
	regions := document["regions"].(map[string]any)
	if document["format"] != float64(1) || len(regions) != 2 || regions["page"].(map[string]any)["session"] != "CCCC" || regions["side"].(map[string]any)["session"] != "DDDD" {
		t.Fatalf("a second put stored %v", document)
	}
	if now, _ := os.ReadFile(otherPath); string(now) != string(other) {
		t.Fatalf("a put of tab-a changed the file of tab-b: %s", now)
	}
	if now, _ := os.ReadFile(filepath.Join(config, "tab-state.json")); string(now) != string(state) {
		t.Fatalf("a session put changed tab-state.json: %s", now)
	}
	if tabs := apply(host.WorkspaceRequest{Kind: "tabSessions"}).([]string); len(tabs) != 2 || tabs[0] != "tab-a" || tabs[1] != "tab-b" {
		t.Fatalf("the listing is %v", tabs)
	}
	for range 2 {
		if removed := apply(host.WorkspaceRequest{Kind: "tabSessionPut", Tab: "tab-a"}); removed != nil {
			t.Fatalf("a null put returned %v", removed)
		}
	}
	if _, err := os.Stat(path); !os.IsNotExist(err) {
		t.Fatalf("a null put left the file (%v)", err)
	}
	if tabs := apply(host.WorkspaceRequest{Kind: "tabSessions"}).([]string); len(tabs) != 1 || tabs[0] != "tab-b" {
		t.Fatalf("the listing after a removal is %v", tabs)
	}
}

// A section surface id names its session file by the RFC 3986 percent-encoding of the id; the listing returns the id again.
// contract: workspace.tab-session.section-surface-file
func TestTabSessionNamesASectionSurfaceFile(t *testing.T) {
	config := t.TempDir()
	store := host.NewWorkspace(config)
	regions := host.Record{"page": map[string]any{"session": "AAAA"}}
	for _, c := range []struct{ tab, file string }{
		{"tab-a", "tab-a.json"},
		{"spc-aaaaaa/left/probe.tree", "spc-aaaaaa%2Fleft%2Fprobe.tree.json"},
		{"spc-aaaaaa/c3:right/probe.dom", "spc-aaaaaa%2Fc3%3Aright%2Fprobe.dom.json"},
		{"spc-aaaaaa/top/probe.tree", "spc-aaaaaa%2Ftop%2Fprobe.tree.json"},
		{"spc-aaaaaa/bottom/probe.tree", "spc-aaaaaa%2Fbottom%2Fprobe.tree.json"},
	} {
		if _, err := store.Apply(host.WorkspaceRequest{Kind: "tabSessionPut", Tab: c.tab, Regions: regions}); err != nil {
			t.Fatalf("put of %s: %v", c.tab, err)
		}
		if _, err := os.Stat(filepath.Join(config, "tab-sessions", c.file)); err != nil {
			t.Fatalf("session file of %s: %v", c.tab, err)
		}
		document, err := store.Apply(host.WorkspaceRequest{Kind: "tabSession", Tab: c.tab})
		if err != nil || document.(host.Record)["regions"] == nil {
			t.Fatalf("read of %s returned %v (%v)", c.tab, document, err)
		}
	}
	listed, err := store.Apply(host.WorkspaceRequest{Kind: "tabSessions"})
	if err != nil || !slices.Equal(listed.([]string), []string{"spc-aaaaaa/bottom/probe.tree", "spc-aaaaaa/c3:right/probe.dom", "spc-aaaaaa/left/probe.tree", "spc-aaaaaa/top/probe.tree", "tab-a"}) {
		t.Fatalf("the listing is %v (%v)", listed, err)
	}
}

// The store takes any non-empty surface id and reads no form of it (docs/spec/exposure.md#surface-ids): an id with "/" that is no
// section surface id, an id with a space, "+", "%" or a letter that is not ASCII, and an id whose file name is 255 bytes each name the
// file of the RFC 3986 percent-encoding of the id inside the folder, which the listing returns as the id.
// contract: workspace.tab-session.any-surface-id
func TestTabSessionTakesAnySurfaceId(t *testing.T) {
	config := t.TempDir()
	store := host.NewWorkspace(config)
	regions := host.Record{"page": map[string]any{"session": "AAAA"}}
	longest := strings.Repeat("a", 255-len(".json"))
	cases := []struct{ tab, file string }{
		{"dialog/x/y/z", "dialog%2Fx%2Fy%2Fz.json"},
		{"../tab-a", "..%2Ftab-a.json"},
		{"left/probe.tree", "left%2Fprobe.tree.json"},
		{"a b+c%d", "a%20b%2Bc%25d.json"},
		{"탭", "%ED%83%AD.json"},
		{longest, longest + ".json"},
	}
	for _, c := range cases {
		if _, err := store.Apply(host.WorkspaceRequest{Kind: "tabSessionPut", Tab: c.tab, Regions: regions}); err != nil {
			t.Fatalf("put of %q: %v", c.tab, err)
		}
		if _, err := os.Stat(filepath.Join(config, "tab-sessions", c.file)); err != nil {
			t.Fatalf("session file of %q: %v", c.tab, err)
		}
		document, err := store.Apply(host.WorkspaceRequest{Kind: "tabSession", Tab: c.tab})
		if err != nil || document.(host.Record)["regions"] == nil {
			t.Fatalf("read of %q returned %v (%v)", c.tab, document, err)
		}
	}
	if _, err := os.Stat(filepath.Join(config, "tab-a.json")); !os.IsNotExist(err) {
		t.Fatalf("the id ../tab-a wrote a file outside the folder: %v", err)
	}
	listed, err := store.Apply(host.WorkspaceRequest{Kind: "tabSessions"})
	want := []string{}
	for _, c := range cases {
		want = append(want, c.tab)
	}
	slices.Sort(want)
	if err != nil || !slices.Equal(listed.([]string), want) {
		t.Fatalf("the listing is %q (%v), want %q", listed, err, want)
	}
}

// A stored session file whose name is not a session id, such as a file of the earlier section id form, is refused by name.
// contract: workspace.tab-session.list-refuses-other-name
func TestTabSessionListRefusesAFileOfAnotherName(t *testing.T) {
	config := t.TempDir()
	store := host.NewWorkspace(config)
	folder := filepath.Join(config, "tab-sessions")
	if err := os.MkdirAll(folder, 0o700); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(folder, ".settings-123"), []byte("{}"), 0o600); err != nil {
		t.Fatal(err)
	}
	if listed, err := store.Apply(host.WorkspaceRequest{Kind: "tabSessions"}); err != nil || len(listed.([]string)) != 0 {
		t.Fatalf("a folder with only a write in progress lists %v (%v), want []", listed, err)
	}
	for _, name := range []string{"a+b", "%41", "%2fx", "%zz"} {
		path := filepath.Join(folder, name+".json")
		if err := os.WriteFile(path, []byte(`{"format":1,"regions":{}}`), 0o600); err != nil {
			t.Fatal(err)
		}
		_, err := store.Apply(host.WorkspaceRequest{Kind: "tabSessions"})
		if want := "tab-sessions/" + name + ".json does not name a surface id"; err == nil || err.Error() != want {
			t.Fatalf("the listing returned %v, want %q", err, want)
		}
		if err := os.Remove(path); err != nil {
			t.Fatal(err)
		}
	}
}

// contract: workspace.tab-session.rejects-other-format, workspace.tab-session.rejects-invalid-request
func TestTabSessionRejectsOtherFormatAndInvalidRequests(t *testing.T) {
	config := t.TempDir()
	store := host.NewWorkspace(config)
	folder := filepath.Join(config, "tab-sessions")
	if err := os.MkdirAll(folder, 0o700); err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(folder, "tab-a.json")
	for _, c := range []struct{ text, found string }{
		{`{"format":2,"regions":{}}`, "tab-sessions/tab-a.json: format must be 1"},
		{`{"regions":{}}`, "tab-sessions/tab-a.json: format must be 1"},
		{`{"format":1,"regions":[]}`, "tab session regions is not an object"},
	} {
		if err := os.WriteFile(path, []byte(c.text), 0o600); err != nil {
			t.Fatal(err)
		}
		_, err := store.Apply(host.WorkspaceRequest{Kind: "tabSession", Tab: "tab-a"})
		if want := path + ": " + c.found; err == nil || err.Error() != want {
			t.Fatalf("a read of %s returned %v, want %q", c.text, err, want)
		}
	}
	for _, c := range []struct {
		req  host.WorkspaceRequest
		want string
	}{
		{host.WorkspaceRequest{Kind: "tabSession"}, "tab session requires a tab"},
		{host.WorkspaceRequest{Kind: "tabSession", Tab: strings.Repeat("a", 251)}, "tab session file name of " + strings.Repeat("a", 251) + " exceeds 255 bytes"},
		{host.WorkspaceRequest{Kind: "tabSessionPut", Tab: strings.Repeat("/", 84), Regions: host.Record{"page": map[string]any{"session": "A"}}}, "tab session file name of " + strings.Repeat("/", 84) + " exceeds 255 bytes"},
		{host.WorkspaceRequest{Kind: "tabSessionPut", Tab: "tab-a", Regions: host.Record{}}, "invalid tab session of tab-a: empty"},
		{host.WorkspaceRequest{Kind: "tabSessionPut", Tab: "tab-a", Regions: host.Record{"page": map[string]any{"session": ""}}}, "invalid tab session region of tab-a: page"},
		{host.WorkspaceRequest{Kind: "tabSessionPut", Tab: "tab-a", Regions: host.Record{"page": map[string]any{"session": "A", "other": 1}}}, "invalid tab session region of tab-a: page"},
		{host.WorkspaceRequest{Kind: "tabSessionPut", Tab: "tab-a", Regions: host.Record{"page": "A"}}, "invalid tab session region of tab-a: page"},
	} {
		if _, err := store.Apply(c.req); err == nil || err.Error() != c.want {
			t.Fatalf("%+v returned %v, want %q", c.req, err, c.want)
		}
	}
}

// contract: workspace.tab-state.rejects-other-format, workspace.tab-state.rejects-invalid-entry
func TestTabStateRejectsOtherFormatAndInvalidEntries(t *testing.T) {
	config := t.TempDir()
	store := host.NewWorkspace(config)
	path := filepath.Join(config, "tab-state.json")
	if err := os.WriteFile(path, []byte(`{"format":2,"tabs":{}}`), 0o600); err != nil {
		t.Fatal(err)
	}
	_, err := store.Apply(host.WorkspaceRequest{Kind: "tabStatePut", Tab: "tab-a", Entry: host.Record{"kept": true}})
	if want := path + ": tab-state.json: format must be 1"; err == nil || err.Error() != want {
		t.Fatalf("a put into format 2 returned %v, want %q", err, want)
	}
	if data, _ := os.ReadFile(path); string(data) != `{"format":2,"tabs":{}}` {
		t.Fatalf("a refused put changed the file: %s", data)
	}
	if err := os.Remove(path); err != nil {
		t.Fatal(err)
	}
	for _, c := range []struct {
		tab   string
		entry host.Record
		want  string
	}{
		{"", host.Record{"kept": true}, "tab state put requires a tab"},
		{"tab-a", host.Record{}, "invalid tab state entry of tab-a: empty"},
		{"tab-a", host.Record{"kept": false}, "invalid tab state entry of tab-a: kept"},
		{"tab-a", host.Record{"label": ""}, "invalid tab state entry of tab-a: label"},
		{"tab-a", host.Record{"state": map[string]any{"format": 0, "value": 1}}, "invalid tab state entry of tab-a: state"},
		{"tab-a", host.Record{"state": map[string]any{"format": 1}}, "invalid tab state entry of tab-a: state"},
		{"tab-a", host.Record{"other": 1}, "invalid tab state entry of tab-a: other"},
	} {
		_, err := store.Apply(host.WorkspaceRequest{Kind: "tabStatePut", Tab: c.tab, Entry: c.entry})
		if err == nil || err.Error() != c.want {
			t.Errorf("put %q %v returned %v, want %q", c.tab, c.entry, err, c.want)
		}
	}
}

// contract: workspace.settings.write-refuses-another-form
func TestProjectSettingsWriteRefusesAnotherFormAndStoresTheCurrentForm(t *testing.T) {
	config := t.TempDir()
	w := host.NewWorkspace(config)
	earlier := t.TempDir()
	apply := func(req host.WorkspaceRequest) {
		t.Helper()
		if _, err := w.Apply(req); err != nil {
			t.Fatal(err)
		}
	}
	apply(host.WorkspaceRequest{Kind: "add", Project: host.Record{"id": "prj-earlier", "root": earlier, "identity": directoryIdentity(t, earlier)}})
	if err := os.MkdirAll(filepath.Join(earlier, ".soksak"), 0o755); err != nil {
		t.Fatal(err)
	}
	file := filepath.Join(earlier, ".soksak", "settings.json")
	const former = `{"gap":6}`
	if err := os.WriteFile(file, []byte(former), 0o644); err != nil {
		t.Fatal(err)
	}
	_, err := w.Apply(host.WorkspaceRequest{Kind: "settings", ID: "prj-earlier", Patch: map[string]any{"gap": 12}})
	if want := file + ": settings.json: format must be 1"; err == nil || err.Error() != want {
		t.Fatalf("a write into a file without the format member returned %v, want %q", err, want)
	}
	if data, _ := os.ReadFile(file); string(data) != former {
		t.Fatalf("a refused write changed the file: %s", data)
	}
	fresh := t.TempDir()
	apply(host.WorkspaceRequest{Kind: "add", Project: host.Record{"id": "prj-fresh", "root": fresh, "identity": directoryIdentity(t, fresh)}})
	apply(host.WorkspaceRequest{Kind: "settings", ID: "prj-fresh", Patch: map[string]any{"gap": 3}})
	assertProjectFileForm(t, filepath.Join(fresh, ".soksak", "settings.json"), map[string]any{"format": float64(1), "gap": float64(3)})
}

// contract: install.stored.rejects-an-earlier-form, workspace.snapshot.reports-refused-stored-files
func TestEarlierStoredFormsAreReportedBySnapshotAndRefusedByWrites(t *testing.T) {
	config := t.TempDir()
	store := host.NewWorkspace(config)
	projects := filepath.Join(config, "projects.json")
	const bare = `[{"id":"prj-a","root":"/x","identity": "6F1D2C3B-4A5B-4C6D-8E9F-0A1B2C3D4E5F:1"}]`
	if err := os.WriteFile(projects, []byte(bare), 0o600); err != nil {
		t.Fatal(err)
	}
	refusal := projects + ": projects: format must be 5, found null"
	snapshot, err := store.Apply(host.WorkspaceRequest{Kind: "snapshot"})
	if want := (host.Record{"projects": []host.Record{}, "common": host.Record{}, "pluginData": host.Record{}, "projectsError": refusal}); err != nil || !reflect.DeepEqual(snapshot, want) {
		t.Fatalf("a bare array of projects returned %#v, %v; want %#v", snapshot, err, want)
	}
	// A file of format 3 holds tabs without the member role (docs/spec/agent-roles.md#tab-role-state), so it is refused as a whole.
	const earlier = `{"format":3,"projects":[{"id":"prj-a","root":"/x","identity": "6F1D2C3B-4A5B-4C6D-8E9F-0A1B2C3D4E5F:1","spaces":[{"id":"s1","layout":` +
		`{"state":{"xs":[0,1],"ys":[0,1],"cards":[{"id":"c1","c0":0,"c1":1,"r0":0,"r1":1}]},"groups":[],"lastCard":1,"leader":"c1"}}]}]}`
	if err := os.WriteFile(projects, []byte(earlier), 0o600); err != nil {
		t.Fatal(err)
	}
	refusal = projects + ": projects: format must be 5, found 3"
	snapshot, err = store.Apply(host.WorkspaceRequest{Kind: "snapshot"})
	if want := (host.Record{"projects": []host.Record{}, "common": host.Record{}, "pluginData": host.Record{}, "projectsError": refusal}); err != nil || !reflect.DeepEqual(snapshot, want) {
		t.Fatalf("a projects.json of format 3 returned %#v, %v; want %#v", snapshot, err, want)
	}
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "add", Project: host.Record{"id": "prj-b", "root": "/y", "identity": "6F1D2C3B-4A5B-4C6D-8E9F-0A1B2C3D4E5F:2"}}); err == nil || err.Error() != refusal {
		t.Fatalf("an add to a projects.json of format 3 returned %v", err)
	}
	if data, _ := os.ReadFile(projects); string(data) != earlier {
		t.Fatalf("a refused projects.json of format 3 changed: %s", data)
	}
	// A write into a missing projects.json stores the current form, format 5.
	if err := os.Remove(projects); err != nil {
		t.Fatal(err)
	}
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "add", Project: host.Record{"id": "prj-b", "root": "/y", "identity": "6F1D2C3B-4A5B-4C6D-8E9F-0A1B2C3D4E5F:2"}}); err != nil {
		t.Fatalf("an add to a missing projects.json returned %v", err)
	}
	var written map[string]any
	if data, err := os.ReadFile(projects); err != nil || json.Unmarshal(data, &written) != nil || written["format"] != float64(5) {
		t.Fatalf("an add to a missing projects.json wrote %#v, %v; want the format 5", written, err)
	}
	if err := os.WriteFile(projects, []byte(bare), 0o600); err != nil {
		t.Fatal(err)
	}
	bareRefusal := projects + ": projects: format must be 5, found null"
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "add", Project: host.Record{"id": "prj-b", "root": "/y", "identity": "6F1D2C3B-4A5B-4C6D-8E9F-0A1B2C3D4E5F:2"}}); err == nil || err.Error() != bareRefusal {
		t.Fatalf("an add to a refused projects.json returned %v", err)
	}
	if data, _ := os.ReadFile(projects); string(data) != bare {
		t.Fatalf("a refused projects.json changed: %s", data)
	}
	if err := os.Remove(projects); err != nil {
		t.Fatal(err)
	}
	settings := filepath.Join(config, "settings.json")
	const former = `{"gap":6}`
	if err := os.WriteFile(settings, []byte(former), 0o600); err != nil {
		t.Fatal(err)
	}
	refusal = settings + ": settings.json: format must be 1"
	snapshot, err = store.Apply(host.WorkspaceRequest{Kind: "snapshot"})
	if want := (host.Record{"projects": []host.Record{}, "common": host.Record{}, "pluginData": host.Record{}, "settingsError": refusal}); err != nil || !reflect.DeepEqual(snapshot, want) {
		t.Fatalf("settings.json without the format member returned %#v, %v; want %#v", snapshot, err, want)
	}
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "settings", Patch: map[string]any{"gap": 3}}); err == nil || err.Error() != refusal {
		t.Fatalf("a settings write to a refused settings.json returned %v", err)
	}
	if data, _ := os.ReadFile(settings); string(data) != former {
		t.Fatalf("a refused settings.json changed: %s", data)
	}
}

func assertProjectFileForm(t *testing.T, path string, want map[string]any) {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	var got map[string]any
	if err := json.Unmarshal(data, &got); err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("%s holds %v, want %v", path, got, want)
	}
}

// contract: workspace.projects.refuses-identity-of-another-form
func TestAProjectWithAnIdentityOfAnotherFormIsRefusedByName(t *testing.T) {
	config := t.TempDir()
	store := host.NewWorkspace(config)
	projects := filepath.Join(config, "projects.json")
	const other = `{"format":4,"projects":[{"id":"prj-a","root":"/x","identity":"1:1"}]}`
	if err := os.WriteFile(projects, []byte(other), 0o600); err != nil {
		t.Fatal(err)
	}
	current, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	refusal := "projects.json: project /x has the identity 1:1, not " + current.DirectoryIdentityForm()
	snapshot, err := store.Apply(host.WorkspaceRequest{Kind: "snapshot"})
	if want := (host.Record{"projects": []host.Record{}, "common": host.Record{}, "pluginData": host.Record{}, "projectsError": refusal}); err != nil || !reflect.DeepEqual(snapshot, want) {
		t.Fatalf("a projects.json with an identity of another form returned %#v, %v; want %#v", snapshot, err, want)
	}
	add := host.WorkspaceRequest{Kind: "add", Project: host.Record{"id": "prj-b", "root": "/y", "identity": "6F1D2C3B-4A5B-4C6D-8E9F-0A1B2C3D4E5F:9"}}
	if _, err := store.Apply(add); err == nil || err.Error() != refusal {
		t.Fatalf("an add to a projects.json with an identity of another form returned %v", err)
	}
	if data, _ := os.ReadFile(projects); string(data) != other {
		t.Fatalf("a refused projects.json changed: %s", data)
	}
}

// contract: workspace.projects.writes-format-5
func TestProjectsWriterWritesFormat5(t *testing.T) {
	config := t.TempDir()
	root := t.TempDir()
	store := host.NewWorkspace(config)
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "add", Project: host.Record{"id": "prj-a", "root": root, "identity": directoryIdentity(t, root)}}); err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(filepath.Join(config, "projects.json"))
	if err != nil {
		t.Fatal(err)
	}
	var written map[string]any
	if err := json.Unmarshal(data, &written); err != nil {
		t.Fatal(err)
	}
	if written["format"] != float64(5) {
		t.Fatalf("projects.json is written with format %v, want 5", written["format"])
	}
}

// A projects.json of a later format is refused as a whole and stays unchanged, the path on which a reader of format 4 refuses format 5
// (docs/spec/installation.md#stored-data-formats).
// contract: workspace.projects.refuses-a-later-format
func TestAProjectsFileOfALaterFormatIsRefusedAndStaysUnchanged(t *testing.T) {
	config := t.TempDir()
	store := host.NewWorkspace(config)
	projects := filepath.Join(config, "projects.json")
	const later = `{"format":6,"projects":[{"id":"prj-a","root":"/x","identity":"6F1D2C3B-4A5B-4C6D-8E9F-0A1B2C3D4E5F:1"}]}`
	if err := os.WriteFile(projects, []byte(later), 0o600); err != nil {
		t.Fatal(err)
	}
	refusal := projects + ": projects: format must be 5, found 6"
	snapshot, err := store.Apply(host.WorkspaceRequest{Kind: "snapshot"})
	if want := (host.Record{"projects": []host.Record{}, "common": host.Record{}, "pluginData": host.Record{}, "projectsError": refusal}); err != nil || !reflect.DeepEqual(snapshot, want) {
		t.Fatalf("a projects.json of format 6 returned %#v, %v; want %#v", snapshot, err, want)
	}
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "add", Project: host.Record{"id": "prj-b", "root": "/y", "identity": "6F1D2C3B-4A5B-4C6D-8E9F-0A1B2C3D4E5F:2"}}); err == nil || err.Error() != refusal {
		t.Fatalf("an add to a projects.json of format 6 returned %v", err)
	}
	if data, _ := os.ReadFile(projects); string(data) != later {
		t.Fatalf("a refused projects.json of format 6 changed: %s", data)
	}
}

// A projects.json of format 4 is read as format 5 with every project and member it holds, a read leaves it unchanged, and the next
// write stores format 5 with every project (docs/spec/installation.md#stored-data-formats).
// contract: workspace.projects.reads-format-4-as-5
func TestAProjectsFileOfFormat4IsReadAsFormat5AndItsNextWriteStoresFormat5(t *testing.T) {
	config := t.TempDir()
	one, two, three := t.TempDir(), t.TempDir(), t.TempDir()
	layout := map[string]any{"state": map[string]any{"root": map[string]any{"card": "main", "data": map[string]any{
		"tabs": []any{map[string]any{"id": "tab-a", "plugin": "alpha", "title": "a", "role": nil}}, "activeId": "tab-a"}}}, "leader": "main", "lastCard": 1}
	projects := []any{
		map[string]any{"id": "prj-one", "root": one, "identity": directoryIdentity(t, one), "title": "one", "color": "#ffb36b", "named": 1,
			"activeSpaceId": "spc-one", "spaces": []any{map[string]any{"id": "spc-one", "title": "SPACE1", "layout": layout}}},
		map[string]any{"id": "prj-two", "root": two, "identity": directoryIdentity(t, two), "title": "two", "color": "#7fe3b0", "named": 1,
			"activeSpaceId": "spc-two", "spaces": []any{map[string]any{"id": "spc-two", "title": "SPACE1", "layout": layout}}},
	}
	earlier := string(must(json.Marshal(map[string]any{"format": 4, "projects": projects})))
	current := string(must(json.Marshal(map[string]any{"format": 5, "projects": projects})))
	file := filepath.Join(config, "projects.json")
	if err := os.WriteFile(file, []byte(current), 0o600); err != nil {
		t.Fatal(err)
	}
	want, err := host.NewWorkspace(config).Apply(host.WorkspaceRequest{Kind: "snapshot"})
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(file, []byte(earlier), 0o600); err != nil {
		t.Fatal(err)
	}
	store := host.NewWorkspace(config)
	got, err := store.Apply(host.WorkspaceRequest{Kind: "snapshot"})
	if err != nil || !reflect.DeepEqual(got, want) {
		t.Fatalf("a projects.json of format 4 read %#v, %v; want the read of format 5 %#v", got, err, want)
	}
	if listed, _ := got.(host.Record)["projects"].([]host.Record); len(listed) != 2 {
		t.Fatalf("a projects.json of format 4 read %d projects, want 2: %#v", len(listed), got)
	}
	if data, _ := os.ReadFile(file); string(data) != earlier {
		t.Fatalf("a read of a projects.json of format 4 changed it: %s", data)
	}
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "add", Project: host.Record{"id": "prj-three", "root": three, "identity": directoryIdentity(t, three)}}); err != nil {
		t.Fatalf("an add to a projects.json of format 4 returned %v", err)
	}
	var written struct {
		Format   any              `json:"format"`
		Projects []map[string]any `json:"projects"`
	}
	if data, err := os.ReadFile(file); err != nil || json.Unmarshal(data, &written) != nil {
		t.Fatalf("projects.json after the add: %v", err)
	}
	if written.Format != float64(5) {
		t.Fatalf("the write after a read of format 4 stored the format %v, want 5", written.Format)
	}
	var ids []string
	for _, project := range written.Projects {
		ids = append(ids, project["id"].(string))
	}
	if strings.Join(ids, ",") != "prj-one,prj-two,prj-three" {
		t.Fatalf("the write after a read of format 4 stored the projects %v, want prj-one, prj-two and prj-three", ids)
	}
	for i, project := range projects {
		if got, want := must(json.Marshal(written.Projects[i])), must(json.Marshal(project)); string(got) != string(want) {
			t.Fatalf("the write after a read of format 4 stored %s, want %s", got, want)
		}
	}
}

// pluginDataSnapshot reads the snapshot of the store at config as JSON text members.
func pluginDataSnapshot(t *testing.T, config string) map[string]json.RawMessage {
	t.Helper()
	snapshot, err := host.NewWorkspace(config).Apply(host.WorkspaceRequest{Kind: "snapshot"})
	if err != nil {
		t.Fatal(err)
	}
	encoded, err := json.Marshal(snapshot)
	if err != nil {
		t.Fatal(err)
	}
	var members map[string]json.RawMessage
	if err := json.Unmarshal(encoded, &members); err != nil {
		t.Fatal(err)
	}
	return members
}

// putPluginData runs the operation pluginData on store and returns its answer.
func putPluginData(store *host.Workspace, plugin, key string, value any, base, fallback string) (any, error) {
	req := host.WorkspaceRequest{Kind: "pluginData", Plugin: plugin, Key: key, Entry: host.Record{"format": 1, "value": value}}
	if base != "" {
		req.Base = json.RawMessage(base)
	}
	if fallback != "" {
		req.Default = json.RawMessage(fallback)
	}
	return store.Apply(req)
}

// The operation pluginData stores one entry of a plugin key in plugin-data.json and leaves the other keys, and the snapshot carries the
// keys as pluginData; a missing file holds no keys (docs/spec/plugins.md#plugin-data).
// contract: workspace.plugin-data.stores-one-entry
func TestThePluginDataOperationStoresOneEntryAndTheSnapshotCarriesIt(t *testing.T) {
	config := t.TempDir()
	if got := string(pluginDataSnapshot(t, config)["pluginData"]); got != "{}" {
		t.Fatalf("the snapshot of a configuration without plugin-data.json carries pluginData %s, want {}", got)
	}
	store := host.NewWorkspace(config)
	for _, write := range []struct {
		plugin, key string
		value       any
	}{{"probe", "accounts", []any{"a"}}, {"probe", "chosen", "a"}, {"other", "accounts", []any{}}} {
		if stored, err := putPluginData(store, write.plugin, write.key, write.value, "", ""); err != nil || stored != true {
			t.Fatalf("pluginData %s %s = %v %v, want true", write.plugin, write.key, stored, err)
		}
	}
	want := `{"other":{"accounts":{"format":1,"value":[]}},"probe":{"accounts":{"format":1,"value":["a"]},"chosen":{"format":1,"value":"a"}}}`
	if got := string(pluginDataSnapshot(t, config)["pluginData"]); got != want {
		t.Fatalf("the snapshot carries pluginData %s, want %s", got, want)
	}
	var file host.Record
	if err := readJSON(t, filepath.Join(config, "plugin-data.json"), &file); err != nil || file["format"] != float64(1) {
		t.Fatalf("plugin-data.json holds %v: %v, want the format 1", file, err)
	}
	for _, refused := range []struct {
		req  host.WorkspaceRequest
		text string
	}{
		{host.WorkspaceRequest{Kind: "pluginData", Key: "k", Entry: host.Record{"format": 1, "value": 1}}, "pluginData requires plugin"},
		{host.WorkspaceRequest{Kind: "pluginData", Plugin: "probe", Entry: host.Record{"format": 1, "value": 1}}, "pluginData requires key"},
		{host.WorkspaceRequest{Kind: "pluginData", Plugin: "probe", Key: "k", Entry: host.Record{"value": 1}}, "pluginData requires entry"},
		{host.WorkspaceRequest{Kind: "pluginData", Plugin: "probe", Key: "k", Entry: host.Record{"format": 0, "value": 1}}, "pluginData requires entry"},
		{host.WorkspaceRequest{Kind: "pluginData", Plugin: "probe", Key: "k", Entry: host.Record{"format": 1, "value": 1}, Base: json.RawMessage("1")}, "pluginData requires base and default"},
	} {
		if _, err := store.Apply(refused.req); err == nil || err.Error() != refused.text {
			t.Fatalf("pluginData %+v fails with %v, want %s", refused.req, err, refused.text)
		}
	}
}

// With base and default the operation stores the entry only when the stored value, or default for a key that stores no entry, equals
// base as a JSON value, and answers false and stores nothing otherwise (docs/spec/plugins.md#plugin-data).
// contract: workspace.plugin-data.replace-compares-base
func TestAPluginDataReplaceStoresOnlyOnItsBase(t *testing.T) {
	config := t.TempDir()
	store := host.NewWorkspace(config)
	steps := []struct {
		value                any
		base, fallback, want string
		stored               bool
	}{
		{map[string]any{"n": 1, "s": "x"}, `[]`, `{}`, `{}`, false},
		{map[string]any{"n": 1, "s": "x"}, `{}`, `{}`, `{"format":1,"value":{"n":1,"s":"x"}}`, true},
		{"second", `{}`, `{}`, `{"format":1,"value":{"n":1,"s":"x"}}`, false},
		{"second", `{"s":"x","n":1.0}`, `{}`, `{"format":1,"value":"second"}`, true},
	}
	for i, step := range steps {
		stored, err := putPluginData(store, "probe", "marks", step.value, step.base, step.fallback)
		if err != nil || stored != step.stored {
			t.Fatalf("step %d: pluginData with base %s = %v %v, want %v", i, step.base, stored, err, step.stored)
		}
		var keys map[string]json.RawMessage
		if raw := pluginDataSnapshot(t, config)["pluginData"]; string(raw) != "{}" {
			var plugins map[string]map[string]json.RawMessage
			if err := json.Unmarshal(raw, &plugins); err != nil {
				t.Fatal(err)
			}
			keys = plugins["probe"]
		}
		got := "{}"
		if entry, held := keys["marks"]; held {
			got = string(entry)
		}
		if got != step.want {
			t.Fatalf("step %d: the key holds %s, want %s", i, got, step.want)
		}
	}
}

// A plugin-data.json that is refused is reported as pluginDataError of the snapshot, which still carries the projects, and refuses each
// operation with its error and stays unchanged (docs/spec/plugins.md#plugin-data).
// contract: workspace.plugin-data.refused-file
func TestARefusedPluginDataFileIsReportedAndRefusesWrites(t *testing.T) {
	config := t.TempDir()
	path := filepath.Join(config, "plugin-data.json")
	for _, refused := range []struct{ text, err string }{
		{`{"format":2,"plugins":{}}`, path + ": plugin-data.json: format must be 1"},
		{`{"format":1,"plugins":{"probe":[]}}`, path + ": plugins.probe must be an object"},
		{`{"format":1}`, path + ": plugin-data.json must hold only format and the object plugins"},
	} {
		if err := os.WriteFile(path, []byte(refused.text), 0600); err != nil {
			t.Fatal(err)
		}
		members := pluginDataSnapshot(t, config)
		var reported string
		if err := json.Unmarshal(members["pluginDataError"], &reported); err != nil || reported != refused.err {
			t.Fatalf("the snapshot of %s reports %s, want %s", refused.text, members["pluginDataError"], refused.err)
		}
		if _, held := members["pluginData"]; held || string(members["projects"]) != "[]" {
			t.Fatalf("the snapshot of %s carries pluginData %s and projects %s, want no pluginData and the projects", refused.text, members["pluginData"], members["projects"])
		}
		if _, err := putPluginData(host.NewWorkspace(config), "probe", "marks", 1, "", ""); err == nil || err.Error() != refused.err {
			t.Fatalf("a write over %s fails with %v, want %s", refused.text, err, refused.err)
		}
		if after, err := os.ReadFile(path); err != nil || string(after) != refused.text {
			t.Fatalf("the refused file holds %s after a write: %v", after, err)
		}
	}
}

// The tab files of the surfaces (docs/spec/projects.md#persistence, F2043): the workbench lists the surfaces that have a folder and removes
// the folder of a surface on the paths that remove its tab state.
// contract: workspace.tab-files.list-and-remove
func TestTabFilesListAndRemoveTheFoldersOfSurfaces(t *testing.T) {
	config := t.TempDir()
	store := host.NewWorkspace(config)
	apply := func(req host.WorkspaceRequest) any {
		t.Helper()
		result, err := store.Apply(req)
		if err != nil {
			t.Fatal(err)
		}
		return result
	}
	if listed := apply(host.WorkspaceRequest{Kind: "tabFiles"}); !reflect.DeepEqual(listed, []string{}) {
		t.Fatalf("an absent folder listed %v, want []", listed)
	}
	surfaces := []string{"tab-b", "tab-a", "spc-abcdef/left/notes.tree", "overlay/tab-a/guiprobe.gui", "dialog/main/notes/@modal-1"}
	for _, surface := range surfaces {
		if _, err := host.TabFileAppend(config, surface, "room.jsonl", "x\n"); err != nil {
			t.Fatal(err)
		}
	}
	want := []string{"dialog/main/notes/@modal-1", "overlay/tab-a/guiprobe.gui", "spc-abcdef/left/notes.tree", "tab-a", "tab-b"}
	if listed := apply(host.WorkspaceRequest{Kind: "tabFiles"}); !reflect.DeepEqual(listed, want) {
		t.Fatalf("the listing is %v, want %v", listed, want)
	}
	if removed := apply(host.WorkspaceRequest{Kind: "tabFilesRemove", Tab: "tab-a"}); removed != nil {
		t.Fatalf("a remove answered %v, want nil", removed)
	}
	if _, err := os.Stat(filepath.Join(config, "tab-files", "tab-a")); !os.IsNotExist(err) {
		t.Fatalf("the removed folder stays: %v", err)
	}
	want = []string{"dialog/main/notes/@modal-1", "overlay/tab-a/guiprobe.gui", "spc-abcdef/left/notes.tree", "tab-b"}
	if listed := apply(host.WorkspaceRequest{Kind: "tabFiles"}); !reflect.DeepEqual(listed, want) {
		t.Fatalf("after the remove the listing is %v, want %v", listed, want)
	}
	if removed := apply(host.WorkspaceRequest{Kind: "tabFilesRemove", Tab: "tab-gone"}); removed != nil {
		t.Fatalf("a remove of a surface without a folder answered %v, want nil", removed)
	}
	if listed := apply(host.WorkspaceRequest{Kind: "tabFiles"}); !reflect.DeepEqual(listed, want) {
		t.Fatalf("a remove of a surface without a folder changed the listing to %v", listed)
	}
}

// contract: workspace.tab-files.list-refuses-other-name
func TestTabFilesListRefusesAFolderOfAnotherName(t *testing.T) {
	config := t.TempDir()
	store := host.NewWorkspace(config)
	if err := os.MkdirAll(filepath.Join(config, "tab-files", "left%2Fprobe.tree"), 0o700); err != nil {
		t.Fatal(err)
	}
	_, err := store.Apply(host.WorkspaceRequest{Kind: "tabFiles"})
	if err == nil || err.Error() != "tab-files/left%2Fprobe.tree does not name a surface with a tab state" {
		t.Fatalf("the listing returned %v, want the refusal of the folder", err)
	}
}

// A placed modal turns into a tab that starts with the tab state of the modal, so its tab files move to the new tab (F2043).
// contract: workspace.tab-files.move
func TestTabFilesMoveTheFolderOfAModalToItsTab(t *testing.T) {
	config := t.TempDir()
	store := host.NewWorkspace(config)
	modal := "dialog/main/notes/@modal-1"
	if _, err := host.TabFileAppend(config, modal, "room.jsonl", "x\n"); err != nil {
		t.Fatal(err)
	}
	if moved, err := store.Apply(host.WorkspaceRequest{Kind: "tabFilesMove", Tab: modal, To: "tab-new"}); err != nil || moved != nil {
		t.Fatalf("the move answered %v, %v", moved, err)
	}
	if read, err := host.TabFileRead(config, "tab-new", "room.jsonl", 0, 2); err != nil || read.Text != "x\n" {
		t.Fatalf("the moved file reads %+v, %v", read, err)
	}
	if listed, err := store.Apply(host.WorkspaceRequest{Kind: "tabFiles"}); err != nil || !reflect.DeepEqual(listed, []string{"tab-new"}) {
		t.Fatalf("after the move the listing is %v, %v", listed, err)
	}
	if moved, err := store.Apply(host.WorkspaceRequest{Kind: "tabFilesMove", Tab: modal, To: "tab-other"}); err != nil || moved != nil {
		t.Fatalf("the move of a surface without a folder answered %v, %v", moved, err)
	}
	if _, err := host.TabFileAppend(config, "tab-b", "room.jsonl", "y\n"); err != nil {
		t.Fatal(err)
	}
	if _, err := store.Apply(host.WorkspaceRequest{Kind: "tabFilesMove", Tab: "tab-b", To: "tab-new"}); err == nil || err.Error() != "tab files of tab-new exist" {
		t.Fatalf("a move onto a folder answered %v", err)
	}
	if read, err := host.TabFileRead(config, "tab-new", "room.jsonl", 0, 2); err != nil || read.Text != "x\n" {
		t.Fatalf("a refused move changed the folder: %+v, %v", read, err)
	}
}
