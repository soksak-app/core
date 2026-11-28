package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// TestAnInvalidAddressShowsItsLineAsTheTextErrorElement checks that an address field draws the line of the web Text under it, as the
// element core.settings-tab.text-error, while the typed value is not an http or https address (packages/workbench/settings-components.js
// ADDRESS_ERROR). The declaration refuses an invalid default, so the value is typed over a valid default.
func TestAnInvalidAddressShowsItsLineAsTheTextErrorElement(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Text","label":"주소","key":"endpoint","kind":"address","default":"https://example.com/a"}`)
	f.run("core.focus.set", map[string]any{"name": "core.settings-tab.text", "index": 0})
	f.settle()
	// The default has 21 characters; the backspace keys empty the field before the invalid value is typed.
	for range 21 {
		f.tester.Key(0, ui.KeyBackspace)
		f.settle()
	}
	f.tester.Type("ftp://x")
	f.settle()
	if lines := exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.text-error"); len(lines) != 1 {
		t.Fatalf("the invalid address has %d core.settings-tab.text-error elements, want 1; the texts are %q", len(lines), f.tester.Texts())
	}
	if !hasText(f, "http:// 또는 https:// 로 시작") {
		t.Fatalf("the invalid address does not draw its line; the texts are %q", f.tester.Texts())
	}
}

// TestAValidAddressShowsNoTextErrorElement checks that an address field whose value is an https address draws no line.
func TestAValidAddressShowsNoTextErrorElement(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Text","label":"주소","key":"endpoint","kind":"address","default":"https://example.com/a"}`)
	if lines := exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.text-error"); len(lines) != 0 {
		t.Fatalf("the valid address has %d core.settings-tab.text-error elements, want 0; the texts are %q", len(lines), f.tester.Texts())
	}
}
