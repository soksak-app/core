package host

import (
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

// A set and a delete write and remove the keychain item of the plugin and key under the service of the settings
// (docs/spec/host-contract.md#contract-cases, settings.secret.host-calls). The test plugin name is unique to the process and time,
// so a run never reads or changes a stored secret of the person, and the service is that of a configuration directory of the
// test, never the plain service of the default directory.
// contract: settings.secret.host-calls
func TestSecretSetAndDeleteWriteAndRemoveTheItemOfThePluginAndKey(t *testing.T) {
	// The keychain runs as a step of the main thread, which the framework of the test runs (main_test.go).
	previousFramework := framework
	framework = mainThreadFramework{}
	t.Cleanup(func() { framework = previousFramework })
	plugin := fmt.Sprintf("test-secret-%d-%d", os.Getpid(), time.Now().UnixNano())
	key := "token"
	service := secretServiceOf(t.TempDir(), "")
	if service == plainSecretService {
		t.Fatalf("the service of a test configuration directory is the plain service %s", service)
	}
	t.Cleanup(func() {
		if err := secretDelete(service, plugin, key); err != nil {
			t.Errorf("the test item of %s.%s was not removed: %v", plugin, key, err)
		}
	})

	if err := secretSet(service, plugin, key, "first"); err != nil {
		t.Fatalf("secretSet refused a valid plugin and key: %v", err)
	}
	stored, err := secretGet(service, plugin, key)
	if err != nil || !stored.Found || stored.Value != "first" {
		t.Fatalf("the item of %s.%s holds %+v (err %v); want the value written by secretSet", plugin, key, stored, err)
	}
	if err := secretDelete(service, plugin, key); err != nil {
		t.Fatalf("secretDelete: %v", err)
	}
	if removed, err := secretGet(service, plugin, key); err != nil || removed.Found {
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
		if err := secretSet("app.soksak.plugin-secret.000000000000", c.plugin, c.key, "x"); err == nil || !strings.Contains(err.Error(), c.want) {
			t.Fatalf("secretSet(%q, %q) answered %v; want a refusal naming %s", c.plugin, c.key, err, c.want)
		}
		if err := secretDelete("app.soksak.plugin-secret.000000000000", c.plugin, c.key); err == nil || !strings.Contains(err.Error(), c.want) {
			t.Fatalf("secretDelete(%q, %q) answered %v; want a refusal naming %s", c.plugin, c.key, err, c.want)
		}
	}
}

// The service of a configuration directory is the plain service for the default directory and the plain service with the first
// 12 hexadecimal digits of the SHA-256 of the canonical path for any other one (docs/spec/settings.md#secret-settings).
// contract: settings.secret.host-calls
func TestTheSecretServiceIsHashedForADirectoryOtherThanTheDefault(t *testing.T) {
	cases := []struct{ name, configDir, defaultDir, want string }{
		{"the example of the spec", "/srv/soksak/test-a", "/srv/soksak/default", "app.soksak.plugin-secret.d95be5b1a12b"},
		{"a trailing slash", "/srv/soksak/test-a/", "/srv/soksak/default", "app.soksak.plugin-secret.d95be5b1a12b"},
		{"no default directory", "/srv/soksak/test-a", "", "app.soksak.plugin-secret.d95be5b1a12b"},
		{"the default directory", "/srv/soksak/default", "/srv/soksak/default/", "app.soksak.plugin-secret"},
	}
	for _, c := range cases {
		if got := secretServiceOf(c.configDir, c.defaultDir); got != c.want {
			t.Fatalf("%s: the service of %q with the default %q is %q; want %q", c.name, c.configDir, c.defaultDir, got, c.want)
		}
	}
}

// The hashed string is the canonical path, with symbolic links resolved, and a default directory reached through a symbolic link is
// the default directory (docs/spec/settings.md#secret-settings).
// contract: settings.secret.host-calls
func TestTheSecretServiceComparesAndHashesTheCanonicalPath(t *testing.T) {
	target := filepath.Join(t.TempDir(), "config")
	if err := os.Mkdir(target, 0o700); err != nil {
		t.Fatal(err)
	}
	link := filepath.Join(t.TempDir(), "link")
	if err := os.Symlink(target, link); err != nil {
		t.Fatal(err)
	}
	canonical, err := filepath.EvalSymlinks(target)
	if err != nil {
		t.Fatal(err)
	}
	if got := secretServiceOf(canonical, link); got != plainSecretService {
		t.Fatalf("the service of %q with the default %q through a link is %q; want %q", canonical, link, got, plainSecretService)
	}
	digest := sha256.Sum256([]byte(canonical))
	want := plainSecretService + "." + hex.EncodeToString(digest[:])[:12]
	if got := secretServiceOf(link, "/srv/soksak/default"); got != want {
		t.Fatalf("the service of %q is %q; want %q, the hash of the canonical path %q", link, got, want, canonical)
	}
}

// The default directory is the user configuration directory of the system joined with the identifier, the directory that the host
// opens without --config-dir (docs/spec/projects.md#persistence).
// contract: settings.secret.host-calls
func TestTheDefaultConfigurationDirectoryIsTheIdentifierUnderTheUserConfigurationDirectory(t *testing.T) {
	base, err := os.UserConfigDir()
	if err != nil {
		t.Skipf("the system names no user configuration directory: %v", err)
	}
	got, err := DefaultConfigDirectory("app.soksak.host-test")
	if err != nil || got != filepath.Join(base, "app.soksak.host-test") {
		t.Fatalf("DefaultConfigDirectory answered %q (err %v); want %q", got, err, filepath.Join(base, "app.soksak.host-test"))
	}
}

// The key of an account of a custom provider is the generic password of the service of the secret settings with the account
// <plugin>/account/<id>, which no secret setting names (docs/spec/plugins.md#custom-providers).
// contract: account.key.host-calls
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
// contract: account.key.host-calls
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
// contract: account.key.host-calls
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
