package workbench_test

import (
	"bytes"
	"encoding/json"
	"os"
	"reflect"
	"testing"
)

// layoutWritesCases is the file of the shared cases of the layout writes (docs/spec/cases/layout-writes.json,
// docs/spec/projects.md#persistence): the plugins of the window, the stored project that it shows, and for each layout command the values
// that the record of the host holds after the command.
type layoutWritesCases struct {
	Description string           `json:"description"`
	Plugins     []map[string]any `json:"plugins"`
	Project     map[string]any   `json:"project"`
	Cases       []struct {
		Name    string         `json:"name"`
		Command string         `json:"command"`
		Params  map[string]any `json:"params"`
		Written map[string]any `json:"written"`
	} `json:"cases"`
}

// layoutWritesDocument is the installed document of the plugins of the case file, with the members of a manifest that the file does not
// state: a view surface for the plugin of a category and a view for each tab overlay.
func layoutWritesDocument(t *testing.T, plugins []map[string]any) string {
	t.Helper()
	view := func(page string) map[string]any { return map[string]any{"kind": "view", "page": page} }
	entries := []map[string]any{}
	for _, plugin := range plugins {
		id := plugin["id"].(string)
		manifest := map[string]any{"maker": "acme", "id": id, "name": id, "description": id, "mark": "f", "icon": `<path d="M1 1h14"/>`}
		if categories, ok := plugin["categories"]; ok {
			manifest["categories"] = categories
			manifest["surface"] = map[string]any{"composition": view("ui/index.html")}
		}
		if overlays, ok := plugin["tabOverlays"].([]any); ok {
			declared := []map[string]any{}
			for _, each := range overlays {
				overlay := map[string]any{}
				for key, value := range each.(map[string]any) {
					overlay[key] = value
				}
				overlay["composition"] = view("ui/" + overlay["id"].(string) + ".html")
				declared = append(declared, overlay)
			}
			manifest["tabOverlays"] = declared
		}
		entries = append(entries, map[string]any{"id": id, "package": "@scope/plugin-" + id, "version": "1.0.0", "folder": "/installed/plugin", "manifest": manifest})
	}
	text, err := json.Marshal(map[string]any{"plugins": entries})
	if err != nil {
		t.Fatal(err)
	}
	return string(text)
}

// layoutWritten returns the values of the case file that the stored record holds: its active space and, for each space, the focused card,
// the active tab of each content card and the member overlay of each tab that stores one.
func layoutWritten(t *testing.T, record map[string]any) map[string]any {
	t.Helper()
	encoded, err := json.Marshal(record)
	if err != nil {
		t.Fatal(err)
	}
	var stored struct {
		ActiveSpaceID string `json:"activeSpaceId"`
		Spaces        []struct {
			ID     string         `json:"id"`
			Layout map[string]any `json:"layout"`
		} `json:"spaces"`
	}
	if err := json.Unmarshal(encoded, &stored); err != nil {
		t.Fatal(err)
	}
	spaces := map[string]any{}
	for _, space := range stored.Spaces {
		active, overlays := map[string]any{}, map[string]any{}
		root := space.Layout["state"].(map[string]any)["root"].(map[string]any)
		for _, card := range treeCards(root) {
			data, ok := card["data"].(map[string]any)
			if !ok {
				continue
			}
			tabs, ok := data["tabs"].([]any)
			if !ok {
				continue
			}
			active[card["id"].(string)] = data["activeId"]
			for _, each := range tabs {
				if overlay, ok := each.(map[string]any)["overlay"]; ok {
					overlays[each.(map[string]any)["id"].(string)] = overlay
				}
			}
		}
		spaces[space.ID] = map[string]any{"focusedId": space.Layout["focusedId"], "active": active, "overlays": overlays}
	}
	return map[string]any{"activeSpaceId": stored.ActiveSpaceID, "spaces": spaces}
}

// contract: layout.write.through-the-host
func TestEachSharedLayoutWriteCaseStoresTheLayoutThroughTheHost(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/layout-writes.json")
	if err != nil {
		t.Fatal(err)
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	var file layoutWritesCases
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("layout-writes.json: %v", err)
	}
	id := file.Project["id"].(string)
	// The host of the tests gives a folder the identity "identity of <root>", which the stored project carries.
	file.Project["identity"] = "identity of " + file.Project["root"].(string)
	stored := &storedHost{installed: layoutWritesDocument(t, file.Plugins), projects: []map[string]any{file.Project}}
	// The window of the tab ports runs the tab commands, core.tab.overlay among them.
	f := newTabShell(t, stored)
	f.shellFixture.run("core.project.activate", map[string]string{"id": id})
	// The cases run in order on one window, each on the layout that the cases before it left.
	for _, item := range file.Cases {
		f.shellFixture.run(item.Command, item.Params)
		if written := layoutWritten(t, stored.project(id)); !reflect.DeepEqual(written, item.Written) {
			t.Fatalf("%s: the host stores %v, want %v", item.Name, written, item.Written)
		}
	}
}
