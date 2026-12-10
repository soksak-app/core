package workbench_test

import (
	"bytes"
	"encoding/json"
	"os"
	"slices"
	"testing"
)

// settingsCategorySelectCases is the file of the shared cases of the select of a plugin setting with a category
// (docs/spec/cases/settings-category-select.json, docs/spec/settings.md#plugins): the plugin.json of each loaded plugin, the key of the
// setting, and for each case the stored common settings, the choices of the select in order as [value, text] and the text of its box.
type settingsCategorySelectCases struct {
	Description string            `json:"description"`
	Plugins     []json.RawMessage `json:"plugins"`
	Key         string            `json:"key"`
	Cases       []struct {
		Name    string         `json:"name"`
		Common  map[string]any `json:"common"`
		Options [][2]string    `json:"options"`
		Shown   string         `json:"shown"`
	} `json:"cases"`
}

// contract: settings.plugins.category-select-lists-the-prompt
func TestEachSharedCategorySelectCaseListsItsChoicesAndShowsItsText(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/settings-category-select.json")
	if err != nil {
		t.Fatal(err)
	}
	var file settingsCategorySelectCases
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("settings-category-select.json: %v", err)
	}
	var entries []map[string]any
	var ids []string
	for _, manifest := range file.Plugins {
		var head struct {
			ID string `json:"id"`
		}
		if err := json.Unmarshal(manifest, &head); err != nil {
			t.Fatal(err)
		}
		ids = append(ids, head.ID)
		entries = append(entries, map[string]any{"id": head.ID, "package": head.ID, "version": "1.0.0", "folder": "/installed/plugin", "manifest": manifest})
	}
	installed, err := json.Marshal(map[string]any{"plugins": entries})
	if err != nil {
		t.Fatal(err)
	}
	for _, c := range file.Cases {
		plugins := enabledPlugins(ids...)
		plugins.core = "1.0.0"
		f := startCategoryShell(t, &storedHost{installed: string(installed), plugins: plugins, common: c.Common})
		// The plugin page is content of the settings tab, which a window without the tab refuses
		// (docs/spec/settings.md#opening-and-closing).
		if err := f.runQuiet("core.settings.open", map[string]any{}); err != nil {
			t.Fatalf("%s: the settings tab did not open: %v", c.Name, err)
		}
		// A setting without a value records the error that asks for a choice, so the frames are drawn without the check of settle.
		if err := f.runQuiet("core.settings-tab.plugin", map[string]any{"plugin": "acme"}); err != nil {
			t.Fatalf("%s: the plugin page of acme did not open: %v", c.Name, err)
		}
		f.pending.drain(t)
		f.tester.Frame()
		var values []string
		for _, entry := range status[map[string]any](t, f, "core.settings-tab")["controls"].([]any) {
			control := entry.(map[string]any)
			if control["name"] != "core.settings-tab.choice" || control["key"] != file.Key {
				continue
			}
			for _, option := range control["options"].([]any) {
				values = append(values, option.(string))
			}
		}
		var want, texts []string
		for _, option := range c.Options {
			want, texts = append(want, option[0]), append(texts, option[1])
		}
		if !slices.Equal(values, want) {
			t.Errorf("%s: the select of %s lists the values %q, want %q", c.Name, file.Key, values, want)
		}
		node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.select-value", file.Key)
		if !ok || node.Text != c.Shown {
			t.Errorf("%s: the box of %s shows %q (drawn %v), want %q", c.Name, file.Key, node.Text, ok, c.Shown)
		}
		f.clickQuiet("core.settings-tab.choice", file.Key)
		shown := f.tester.Texts()
		at := 0
		for _, each := range shown {
			if at < len(texts) && each == texts[at] {
				at++
			}
		}
		if at != len(texts) {
			t.Errorf("%s: the open select of %s shows %q, want the choices %q in order", c.Name, file.Key, shown, texts)
		}
	}
}
