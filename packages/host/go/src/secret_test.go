package host

import (
	"fmt"
	"os"
	"strings"
	"testing"
	"time"
)

// A set and a delete write and remove the keychain item of the plugin and key under the service of the settings
// (docs/spec/host-contract.md#contract-cases, settings.secret.host-calls). The test plugin name is unique to the process and time,
// so a run never reads or changes a stored secret of the person.
// contract: settings.secret.host-calls
func TestSecretSetAndDeleteWriteAndRemoveTheItemOfThePluginAndKey(t *testing.T) {
	// The keychain runs as a step of the main thread, which the framework of the test runs (main_test.go).
	previousFramework := framework
	framework = mainThreadFramework{}
	t.Cleanup(func() { framework = previousFramework })
	plugin := fmt.Sprintf("test-secret-%d-%d", os.Getpid(), time.Now().UnixNano())
	key := "token"
	t.Cleanup(func() {
		if err := secretDelete(plugin, key); err != nil {
			t.Errorf("the test item of %s.%s was not removed: %v", plugin, key, err)
		}
	})

	if err := secretSet(plugin, key, "first"); err != nil {
		t.Fatalf("secretSet refused a valid plugin and key: %v", err)
	}
	stored, err := secretGet(plugin, key)
	if err != nil || !stored.Found || stored.Value != "first" {
		t.Fatalf("the item of %s.%s holds %+v (err %v); want the value written by secretSet", plugin, key, stored, err)
	}
	if err := secretDelete(plugin, key); err != nil {
		t.Fatalf("secretDelete: %v", err)
	}
	if removed, err := secretGet(plugin, key); err != nil || removed.Found {
		t.Fatalf("the item is still stored after secretDelete (found %v, err %v)", removed.Found, err)
	}
}

// A plugin id or key that does not match the identifier form is refused before the keychain is called, and the refusal names the
// argument (docs/spec/host-contract.md#contract-cases, settings.secret.host-calls).
// contract: settings.secret.host-calls
func TestSecretRefusesAnInvalidPluginIDOrKeyBeforeTheStore(t *testing.T) {
	cases := []struct{ plugin, key, want string }{
		{"Not An Id", "token", "plugin id"},
		{"probe", "Bad Key", "key"},
		{"", "token", "plugin id"},
	}
	for _, c := range cases {
		if err := secretSet(c.plugin, c.key, "x"); err == nil || !strings.Contains(err.Error(), c.want) {
			t.Fatalf("secretSet(%q, %q) answered %v; want a refusal naming %s", c.plugin, c.key, err, c.want)
		}
		if err := secretDelete(c.plugin, c.key); err == nil || !strings.Contains(err.Error(), c.want) {
			t.Fatalf("secretDelete(%q, %q) answered %v; want a refusal naming %s", c.plugin, c.key, err, c.want)
		}
	}
}
