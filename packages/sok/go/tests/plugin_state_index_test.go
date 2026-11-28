package tests

import (
	"encoding/json"
	"path/filepath"
	"regexp"
	"strings"
	"testing"
)

// stateIndexPlugins decodes the index of the plugin state JSON text into the plugin entries.
func stateIndexPlugins(t *testing.T, text string) []map[string]any {
	t.Helper()
	var state map[string]any
	if err := json.Unmarshal([]byte(text), &state); err != nil {
		t.Fatal(err)
	}
	index, ok := state["index"].(map[string]any)
	if !ok {
		t.Fatalf("state index = %s", text)
	}
	plugins, ok := index["plugins"].([]any)
	if !ok {
		t.Fatalf("state index plugins = %s", text)
	}
	var entries []map[string]any
	for _, plugin := range plugins {
		entries = append(entries, plugin.(map[string]any))
	}
	return entries
}

// contract: cli.plugin.state-index-fields
func TestPluginsStateCarriesTheMakerCategoriesAndUpdatedOfEachPlugin(t *testing.T) {
	config := t.TempDir()
	index := pluginVersions(t, "0.2.0")
	runJSON(t, "registry", "use", index, "--config-dir", config)
	entries := stateIndexPlugins(t, stateJSON(t, config))
	if len(entries) != 1 {
		t.Fatalf("state index plugins = %v", entries)
	}
	entry := entries[0]
	if entry["maker"] != "soksak" {
		t.Fatalf("maker = %v", entry["maker"])
	}
	if categories, ok := entry["categories"].([]any); !ok || len(categories) != 0 {
		t.Fatalf("categories = %v", entry["categories"])
	}
	if updated, _ := entry["updated"].(string); !regexp.MustCompile(`^[0-9]{4}-[0-9]{2}-[0-9]{2}$`).MatchString(updated) {
		t.Fatalf("updated = %v", entry["updated"])
	}
}

// contract: cli.plugin.state-index-format-error
func TestPluginsStateHoldsTheFormatErrorOfAnIndexOfAnotherFormat(t *testing.T) {
	config := t.TempDir()
	index := filepath.Join(config, "index.json")
	writeTree(t, config, map[string]string{
		"index.json":            `{"format":2,"plugins":[],"sidecars":[],"packs":[],"revoked":{"plugins":[],"sidecars":[]}}`,
		"plugins/registry.json": `{"format":1,"index":"file://` + index + `"}`,
	})
	if text := stateJSON(t, config); !strings.Contains(text, `"index":{"error":"`+index+`: registry index: format must be 4, found 2"}`) {
		t.Fatalf("state with a format 2 index = %s", text)
	}
}
