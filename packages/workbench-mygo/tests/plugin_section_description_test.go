package workbench_test

import (
	"strings"
	"testing"
)

// A plugin page draws the description of each declared section above its box, the boundary label of the section, as the web page does
// (docs/spec/settings.md#declarations). The document declares two sections with a description on the page of the plugin acme: one with
// its items and one with no items.
func TestAPluginPageDrawsTheDescriptionOfEachDeclaredSection(t *testing.T) {
	document := strings.Replace(acmeDocument, `"sections":[{"id":"s","label":"S","items":[`,
		`"sections":[{"id":"s","label":"S","description":"섹션 설명 문장.","items":[`, 1)
	document = strings.Replace(document, `"sections":[{"id":"s","label":"S","description":"섹션 설명 문장.","items":[`,
		`"sections":[{"id":"e","label":"E","description":"빈 섹션 설명.","items":[]},{"id":"s","label":"S","description":"섹션 설명 문장.","items":[`, 1)
	stored := acme()
	stored.installed = document
	f := startedShell(t, stored)
	f.click("core.chrome.settings", "")
	f.runQuiet("core.settings-tab.plugin", map[string]any{"plugin": "acme"})
	f.settle()
	for _, description := range []string{"섹션 설명 문장.", "빈 섹션 설명."} {
		if _, ok := textNodeOf(f.tester.ElementTree(), description); !ok {
			t.Errorf("the plugin page shows no description %q of a declared section; the texts are %q", description, f.tester.Texts())
		}
	}
}
