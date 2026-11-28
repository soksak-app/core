package sok

import "testing"

// setupStatusManifest is a valid view plugin with one settings page whose only item is a SetupStatus over the given commands, and
// whose exposes declares the commands probe.add, probe.rename and probe.remove.
func setupStatusManifest(commands []any) map[string]any {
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
				map[string]any{"component": "SetupStatus", "label": "Setup", "source": "probe.setup", "commands": commands},
			}}},
		}},
	}
}

// A SetupStatus names by position its check, install and change commands, and a manifest that names three declared commands is accepted.
func TestASetupStatusWithThreeDeclaredCommandsIsAccepted(t *testing.T) {
	manifest := setupStatusManifest([]any{"probe.add", "probe.rename", "probe.remove"})
	if err := ValidateManifest(manifest); err != nil {
		t.Fatalf("a SetupStatus with three declared commands was refused: %v", err)
	}
}

// A SetupStatus with two commands is refused with the reason that it needs the three roles.
func TestASetupStatusWithTwoCommandsIsRefused(t *testing.T) {
	manifest := setupStatusManifest([]any{"probe.add", "probe.rename"})
	err := ValidateManifest(manifest)
	if err == nil {
		t.Fatal("a SetupStatus with two commands was accepted")
	}
	if want := "plugin probe: plugin.json settings: page agents, section main, item 0: component SetupStatus needs the three commands check, install and change"; err.Error() != want {
		t.Fatalf("error = %q, want %q", err.Error(), want)
	}
}

// A SetupStatus command that the plugin does not declare is refused with its position and name.
func TestASetupStatusWithAnUndeclaredCommandIsRefused(t *testing.T) {
	manifest := setupStatusManifest([]any{"probe.add", "probe.rename", "probe.missing"})
	err := ValidateManifest(manifest)
	if err == nil {
		t.Fatal("a SetupStatus with an undeclared command was accepted")
	}
	if want := "plugin probe: plugin.json settings: page agents, section main, item 0: component SetupStatus command 3 probe.missing is not a declared command"; err.Error() != want {
		t.Fatalf("error = %q, want %q", err.Error(), want)
	}
}
