package sok

import "testing"

// grantsManifest is a valid view plugin that depends on the sidecar probe-files and declares the global folder setting assets.
// Its grants member is set when grants is not nil (docs/spec/sidecars.md#folder-grant).
func grantsManifest(grants any) map[string]any {
	item := map[string]any{"component": "Folder", "key": "assets", "label": "Assets", "command": "choose-assets", "default": "~/Projects", "scope": "global"}
	page := map[string]any{"id": "probe", "label": "Probe", "description": "Probe settings.",
		"sections": []any{map[string]any{"id": "main", "label": "Main", "description": "Main section.", "items": []any{item}}}}
	manifest := map[string]any{
		"id":           "probe",
		"maker":        "soksak",
		"name":         "Probe",
		"description":  "Sample.",
		"surface":      map[string]any{"composition": map[string]any{"kind": "view", "page": "ui/page.html"}},
		"mark":         "P",
		"icon":         "<svg></svg>",
		"dependencies": map[string]any{"@scope/probe-files": "^0.0.14"},
		"settings":     []any{page},
	}
	if grants != nil {
		manifest["grants"] = grants
	}
	return manifest
}

// A plugin without grants is accepted, and so is a grant that names a dependency and a global folder setting.
// contract: manifest.grant.names-a-dependency-and-a-global-folder
func TestGrantNamingDependencyAndGlobalFolderIsAccepted(t *testing.T) {
	if err := ValidateManifest(grantsManifest(nil)); err != nil {
		t.Fatalf("a plugin without grants is refused: %v", err)
	}
	grant := map[string]any{"sidecar": "@scope/probe-files", "setting": "assets"}
	if err := ValidateManifest(grantsManifest([]any{grant})); err != nil {
		t.Fatalf("a valid grant is refused: %v", err)
	}
}

// A grants member that is malformed or names an unknown member, a sidecar that is not a dependency, a setting that is not a
// global folder, or a repeated pair is refused with the reason that plugin-api gives.
// contract: manifest.grant.refusals-name-the-reason
func TestGrantRefusalsNameTheReason(t *testing.T) {
	grant := map[string]any{"sidecar": "@scope/probe-files", "setting": "assets"}
	cases := map[string]struct {
		grants any
		want   string
	}{
		"not an array":         {map[string]any{}, "plugin probe: grants must be an array"},
		"not an object":        {[]any{"assets"}, "plugin probe: grant must be an object"},
		"unknown field":        {[]any{map[string]any{"sidecar": "@scope/probe-files", "setting": "assets", "operations": []any{"list"}}}, "plugin probe grant: unknown field operations"},
		"sidecar not declared": {[]any{map[string]any{"sidecar": "@scope/other", "setting": "assets"}}, "plugin probe: grant sidecar @scope/other is not a dependency"},
		"setting not declared": {[]any{map[string]any{"sidecar": "@scope/probe-files", "setting": "missing"}}, "plugin probe: grant setting missing is not a global folder setting"},
		"repeated pair":        {[]any{grant, grant}, "plugin probe: grant @scope/probe-files assets is repeated"},
	}
	for name, c := range cases {
		err := ValidateManifest(grantsManifest(c.grants))
		if err == nil || err.Error() != c.want {
			t.Fatalf("%s: error = %v, want %q", name, err, c.want)
		}
	}
}

// A manifest with a grant error and a settings item error reports the grant error first, as plugin-api does: plugin-api checks the
// grants before the items of the settings declaration.
// contract: manifest.grant.error-comes-before-a-settings-item-error
func TestGrantErrorComesBeforeASettingsItemError(t *testing.T) {
	manifest := grantsManifest([]any{map[string]any{"sidecar": "@scope/other", "setting": "assets"}})
	section := manifest["settings"].([]any)[0].(map[string]any)["sections"].([]any)[0].(map[string]any)
	item := section["items"].([]any)[0].(map[string]any)
	delete(item, "command")
	want := "plugin probe: grant sidecar @scope/other is not a dependency"
	if err := ValidateManifest(manifest); err == nil || err.Error() != want {
		t.Fatalf("error = %v, want %q", err, want)
	}
}
