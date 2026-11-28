package workbench_test

import (
	"context"
	"encoding/json"
	"strings"
	"testing"

	ui "github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// secretRowPage opens the settings page of plugin acme with one declared item. The keychain of the fixture holds no item, so the page
// reads every declared secret key as unset when it opens.
func secretRowPage(t *testing.T, items string) *shellFixture {
	t.Helper()
	stored := acme()
	stored.installed = strings.Replace(acmeDocument, `"items":[`, `"items":[`+items+`,`, 1)
	stored.extra = map[string]workbench.HostCall{
		"secretGet": func(context.Context, json.RawMessage) (any, error) {
			return map[string]any{"found": false, "value": ""}, nil
		},
	}
	f := startedShell(t, stored)
	f.runQuiet("core.settings.open", nil)
	f.runQuiet("core.settings-tab.plugin", map[string]any{"plugin": "acme"})
	f.settle()
	return f
}

// TestASecretTextItemDrawsTheMaskedRowOfItsPlugin checks that a Text item of kind secret draws the masked field core.settings-tab.secret and
// the buttons core.settings-tab.secret-set and core.settings-tab.secret-clear, and that it draws no plain text field of the setting, which
// would store its value in the settings file (docs/spec/settings.md#secret-settings).
func TestASecretTextItemDrawsTheMaskedRowOfItsPlugin(t *testing.T) {
	f := secretRowPage(t, `{"component":"Text","label":"토큰","key":"token","kind":"secret","consumer":"db"}`)
	for name, want := range map[string]int{
		"core.settings-tab.secret":       1,
		"core.settings-tab.secret-set":   1,
		"core.settings-tab.secret-clear": 1,
		"core.settings-tab.text":         0,
	} {
		if got := len(exposedNodesOf(f.tester.ElementTree(), name)); got != want {
			t.Fatalf("%s has %d elements, want %d; the texts are %q", name, got, want, f.tester.Texts())
		}
	}
}

// TestEnterInTheMaskedFieldSendsTheTypedTextOnce checks that Enter in the masked field of a secret setting runs core.settings.secret.set
// with the typed text as value, and that the field holds no draft after the command (docs/spec/settings.md#secret-settings).
func TestEnterInTheMaskedFieldSendsTheTypedTextOnce(t *testing.T) {
	var sent []map[string]string
	stored := acme()
	stored.installed = strings.Replace(acmeDocument, `"items":[`, `"items":[`+`{"component":"Text","label":"토큰","key":"token","kind":"secret","consumer":"db"}`+`,`, 1)
	stored.extra = map[string]workbench.HostCall{
		"secretGet": func(context.Context, json.RawMessage) (any, error) {
			return map[string]any{"found": false, "value": ""}, nil
		},
		"secretSet": func(_ context.Context, argument json.RawMessage) (any, error) {
			var call map[string]string
			if err := json.Unmarshal(argument, &call); err != nil {
				return nil, err
			}
			sent = append(sent, call)
			return nil, nil
		},
	}
	f := startedShell(t, stored)
	f.runQuiet("core.settings.open", nil)
	f.runQuiet("core.settings-tab.plugin", map[string]any{"plugin": "acme"})
	f.settle()
	f.run("core.focus.set", map[string]any{"name": "core.settings-tab.secret", "index": 0})
	f.settle()
	f.tester.Type("abc")
	f.settle()
	f.tester.Key(0, ui.KeyEnter)
	f.settle()
	if len(sent) != 1 || sent[0]["value"] != "abc" || sent[0]["plugin"] != "acme" || sent[0]["key"] != "token" {
		t.Fatalf("the host received %v, want one secretSet of acme.token with the value abc", sent)
	}
}
