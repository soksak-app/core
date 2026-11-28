package sok

import "testing"

// setupStatusManifest is a valid view plugin with one settings page whose only item is a SetupStatus over the commands probe.add,
// probe.rename and probe.remove, which its exposes declares.
func setupStatusManifest() map[string]any {
	return map[string]any{
		"maker":       "acme",
		"id":          "probe",
		"name":        "Probe",
		"description": "Sample.",
		"surface":     map[string]any{"composition": map[string]any{"kind": "view", "page": "ui/page.html"}},
		"mark":        "P",
		"icon":        "<svg></svg>",
		"exposes": map[string]any{"commands": []any{
			map[string]any{"name": "probe.add", "description": "Adds.", "params": map[string]any{"type": "object"}, "result": map[string]any{"type": "null"}},
			map[string]any{"name": "probe.rename", "description": "Renames.", "params": map[string]any{"type": "object"}, "result": map[string]any{"type": "null"}},
			map[string]any{"name": "probe.remove", "description": "Removes.", "params": map[string]any{"type": "object"}, "result": map[string]any{"type": "null"}},
		}},
		"settings": []any{map[string]any{
			"id": "agents", "label": "Agents", "description": "Sample.",
			"sections": []any{map[string]any{"id": "main", "label": "Main", "items": []any{
				map[string]any{"component": "SetupStatus", "label": "Setup", "source": "probe.setup", "commands": []any{"probe.add", "probe.rename", "probe.remove"}},
			}}},
		}},
	}
}

// A plugin page that holds a SetupStatus is refused as a core status, whatever its commands, because a plugin item reads only its own
// statuses (docs/spec/settings.md#declarations).
// contract: manifest.setup-status.refused-on-a-plugin-page
func TestASetupStatusOnAPluginPageIsRefusedAsACoreStatus(t *testing.T) {
	err := ValidateManifest(setupStatusManifest())
	if err == nil {
		t.Fatal("a SetupStatus on a plugin page was accepted")
	}
	if want := "plugin probe: plugin.json settings: page agents, section main, item 0: component SetupStatus reads a core status and is not allowed on a plugin page"; err.Error() != want {
		t.Fatalf("error = %q, want %q", err.Error(), want)
	}
}
