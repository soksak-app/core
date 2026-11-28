package workbench_test

import (
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// TestAnAddressWithoutAHostIsRefusedAsTheWebRuleRefusesIt checks that the store refuses an address that is an http or https
// prefix without a host, as the web rule isSettingAddress refuses it (packages/plugin-api/index.js), and accepts an address with a host.
func TestAnAddressWithoutAHostIsRefusedAsTheWebRuleRefusesIt(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes, workbench.SettingDefinition{Key: "acme.endpoint", Plugin: "acme", Type: "address", Default: ""})
	if err := store.Begin(nil, nil, ""); err != nil {
		t.Fatal(err)
	}
	for _, value := range []string{"https://", "http:///path", "https:/example.com"} {
		err := store.Set(map[string]any{"acme.endpoint": value}, "common")
		want := "Invalid setting acme.endpoint: address value must be empty or an http or https address"
		if err == nil || err.Error() != want {
			t.Errorf("%q: %v, want %s", value, err, want)
		}
	}
	if err := store.Set(map[string]any{"acme.endpoint": "https://example.com/a"}, "common"); err != nil {
		t.Fatalf("an address with a host is refused: %v", err)
	}
}
