package host

import (
	"crypto/sha256"
	"encoding/hex"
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
