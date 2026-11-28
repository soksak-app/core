package workbench_test

import (
	"context"
	"encoding/json"
	"strings"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// secretBadgePage opens the settings page of plugin acme with one declared secret item, and the keychain answers the read of each key with
// found: the key of the item holds a stored value when stored is true.
func secretBadgePage(t *testing.T, stored bool) *shellFixture {
	t.Helper()
	page := acme()
	page.installed = strings.Replace(acmeDocument, `"items":[`, `"items":[`+`{"component":"Text","label":"토큰","key":"token","kind":"secret","consumer":"db"}`+`,`, 1)
	page.extra = map[string]workbench.HostCall{
		"secretGet": func(context.Context, json.RawMessage) (any, error) {
			return map[string]any{"found": stored, "value": ""}, nil
		},
	}
	f := startedShell(t, page)
	f.runQuiet("core.settings.open", nil)
	f.runQuiet("core.settings-tab.plugin", map[string]any{"plugin": "acme"})
	f.settle()
	return f
}

// TestTheStoredStateOfASecretRowIsItsBadge checks that the row of a secret setting shows the badge Set for a stored value and the badge
// Not set for a key without one, as the web row does (docs/spec/settings.md#secret-settings).
func TestTheStoredStateOfASecretRowIsItsBadge(t *testing.T) {
	for _, tc := range []struct {
		stored bool
		label  string
	}{{true, "설정됨"}, {false, "설정 안 됨"}} {
		f := secretBadgePage(t, tc.stored)
		badges := exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.secret-state")
		if len(badges) != 1 {
			t.Fatalf("stored=%v: the secret row has %d core.settings-tab.secret-state elements, want 1; the texts are %q", tc.stored, len(badges), f.tester.Texts())
		}
		if !hasText(f, tc.label) {
			t.Fatalf("stored=%v: the row does not draw the badge %q; the texts are %q", tc.stored, tc.label, f.tester.Texts())
		}
	}
}
