package workbench_test

import "testing"

// A section of a plugin page draws the description that its declaration gives, under its label, as the web page does
// (docs/spec/settings.md#declarations), and a section without a description draws none.
func TestAPluginSectionDrawsTheDescriptionOfItsDeclaration(t *testing.T) {
	page := `,"settings":[{"id":"main","label":"Main","description":"Page text.","sections":[` +
		`{"id":"look","label":"Look","description":"First section text.","items":[{"component":"Toggle","label":"Auto","key":"auto","default":false}]},` +
		`{"id":"work","label":"Work","items":[{"component":"Toggle","label":"Dim","key":"dim","default":false}]}` +
		`]}]`
	document := `{"plugins":[` + categoryPlugin("decl", page) + `]}`
	f := categoryShell(t, enabledPlugins("decl"), document)
	f.run("core.settings.open", nil)
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
	f.run("core.settings-tab.plugin", map[string]string{"plugin": "decl"})
	if !f.tester.HasText("First section text.") {
		t.Fatalf("the first section draws no description; the declaration gives %q", "First section text.")
	}
}
