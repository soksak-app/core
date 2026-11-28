package sok

import (
	"strings"
	"testing"
)

// The newest version of a registry plugin is the highest semver version, and a version that is not semver is refused with its text,
// not skipped (the Rust registry test of the same name, packages/sok/rust/src/registry_test.rs).
// contract: cli.registry.newest-version-is-semver
func TestNewestVersionIsTheHighestSemverVersion(t *testing.T) {
	plugin := &RegistryPlugin{ID: "p", Versions: []PluginVersion{{Version: "1.0.0"}, {Version: "1.2.0"}, {Version: "1.1.9"}}}
	newest, err := newestVersion(plugin)
	if err != nil {
		t.Fatalf("the newest version was refused: %v", err)
	}
	if newest.Version != "1.2.0" {
		t.Fatalf("the newest version is %s, want 1.2.0", newest.Version)
	}
}

// contract: cli.registry.newest-version-is-semver
func TestNewestVersionRefusesAVersionThatIsNotSemver(t *testing.T) {
	plugin := &RegistryPlugin{ID: "p", Versions: []PluginVersion{{Version: "1.0.0"}, {Version: "v2"}}}
	_, err := newestVersion(plugin)
	if err == nil || !strings.HasPrefix(err.Error(), "plugin p version v2 ") {
		t.Fatalf("a version that is not semver answered %v; want a refusal that starts with plugin p version v2", err)
	}
}
