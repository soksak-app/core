package host

import (
	"encoding/json"
	"fmt"
	"os"
	"strings"
	"testing"
	"time"
)

// The key of an account of a custom provider is the generic password of the service of the secret settings with the account
// <plugin>/account/<id>, which no secret setting names (docs/spec/plugins.md#custom-providers).
func TestTheAccountKeyIsTheItemOfThePluginAccountAndID(t *testing.T) {
	account, err := accountKeyAccount("agents", "mesh")
	if err != nil || account != "agents/account/mesh" {
		t.Fatalf("the keychain account of agents/mesh is %q (err %v); want agents/account/mesh", account, err)
	}
	if secretKeyIdentifier.MatchString("account/mesh") {
		t.Fatal("a secret setting key may name account/mesh, so a setting could share the item of an account key")
	}
}

// accountKeySet, accountKeyGet and accountKeyDelete refuse a plugin and an id with the texts of accountHomeCreate, and accountKeySet a
// value that is not a non-empty text, before the keychain is called; no refusal holds the value
// (docs/spec/native-surfaces.md#account-runs).
func TestTheAccountKeyCallsRefuseAPluginAnIDAndAValueBeforeTheStore(t *testing.T) {
	const service = "app.soksak.plugin-secret.000000000000"
	cases := []struct {
		plugin, id, value, want string
	}{
		{"Not An Id", "mesh", `"fake-key-0000"`, "account home: plugin Not An Id is not a plugin identifier"},
		{"", "mesh", `"fake-key-0000"`, "account home: plugin  is not a plugin identifier"},
		{"agents", "Mesh", `"fake-key-0000"`, "account home Mesh is not an account identifier"},
		{"agents", "../x", `"fake-key-0000"`, "account home ../x is not an account identifier"},
		{"agents", "", `"fake-key-0000"`, "account home  is not an account identifier"},
	}
	for _, c := range cases {
		if err := accountKeySet(service, c.plugin, c.id, json.RawMessage(c.value)); err == nil || err.Error() != c.want {
			t.Errorf("accountKeySet(%q, %q) answered %v; want %s", c.plugin, c.id, err, c.want)
		}
		if _, err := accountKeyGet(service, c.plugin, c.id); err == nil || err.Error() != c.want {
			t.Errorf("accountKeyGet(%q, %q) answered %v; want %s", c.plugin, c.id, err, c.want)
		}
		if err := accountKeyDelete(service, c.plugin, c.id); err == nil || err.Error() != c.want {
			t.Errorf("accountKeyDelete(%q, %q) answered %v; want %s", c.plugin, c.id, err, c.want)
		}
	}
	for _, value := range []string{`""`, `null`, `42`, `["fake-key-0000"]`, `{"key":"fake-key-0000"}`, ``} {
		err := accountKeySet(service, "agents", "mesh", json.RawMessage(value))
		if err == nil || err.Error() != "account key mesh: the value is not a non-empty text" {
			t.Errorf("accountKeySet with the value %s answered %v", value, err)
		}
		if err != nil && strings.Contains(err.Error(), "fake-key-0000") {
			t.Errorf("the refusal of the value %s holds the value: %v", value, err)
		}
	}
}

// A set, a get and a delete write, read and remove the item <plugin>/account/<id> of the service of the configuration directory, and a
// delete of a missing item succeeds. The plugin name is unique to the process and time, and the service is the hashed service of a
// test configuration directory, so a run never reads or changes a stored key of the person.
func TestTheAccountKeyCallsWriteReadAndRemoveTheItem(t *testing.T) {
	previousFramework := framework
	framework = mainThreadFramework{}
	t.Cleanup(func() { framework = previousFramework })
	plugin := fmt.Sprintf("test-account-key-%d-%d", os.Getpid(), time.Now().UnixNano())
	id := "mesh"
	service := secretServiceOf(t.TempDir(), "")
	if service == plainSecretService {
		t.Fatalf("the service of a test configuration directory is the plain service %s", service)
	}
	t.Cleanup(func() {
		if err := accountKeyDelete(service, plugin, id); err != nil {
			t.Errorf("the test item of %s/account/%s was not removed: %v", plugin, id, err)
		}
	})
	if missing, err := accountKeyGet(service, plugin, id); err != nil || missing.Found || missing.Value != "" {
		t.Fatalf("accountKeyGet before a set answered %+v (err %v); want {found false, value \"\"}", missing, err)
	}
	if err := accountKeySet(service, plugin, id, json.RawMessage(`"fake-key-0000"`)); err != nil {
		t.Fatalf("accountKeySet: %v", err)
	}
	stored, err := accountKeyGet(service, plugin, id)
	if err != nil || !stored.Found || stored.Value != "fake-key-0000" {
		t.Fatalf("accountKeyGet after the set answered found %v (err %v); want the stored key", stored.Found, err)
	}
	// The item is the account key and no secret setting: the secret setting of the same plugin and the key id is another item.
	if setting, err := secretGet(service, plugin, id); err != nil || setting.Found {
		t.Fatalf("the secret setting %s.%s reads the account key (found %v, err %v)", plugin, id, setting.Found, err)
	}
	if err := accountKeyDelete(service, plugin, id); err != nil {
		t.Fatalf("accountKeyDelete: %v", err)
	}
	if removed, err := accountKeyGet(service, plugin, id); err != nil || removed.Found {
		t.Fatalf("the key is still stored after accountKeyDelete (found %v, err %v)", removed.Found, err)
	}
	if err := accountKeyDelete(service, plugin, id); err != nil {
		t.Fatalf("a delete of a missing item answered %v", err)
	}
}
