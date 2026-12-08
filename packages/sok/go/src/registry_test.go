package sok

import (
	"archive/tar"
	"bytes"
	"compress/gzip"
	"maps"
	"slices"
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

// sidecarRelease is a sidecar release whose package folder holds the files of contents.
func sidecarRelease(t *testing.T, contents map[string]string) []byte {
	t.Helper()
	var buffer bytes.Buffer
	zipped := gzip.NewWriter(&buffer)
	release := tar.NewWriter(zipped)
	for _, name := range slices.Sorted(maps.Keys(contents)) {
		content := contents[name]
		header := &tar.Header{Name: packageRoot + name, Mode: 0o755, Size: int64(len(content)), Typeflag: tar.TypeReg}
		if err := release.WriteHeader(header); err != nil {
			t.Fatal(err)
		}
		if _, err := release.Write([]byte(content)); err != nil {
			t.Fatal(err)
		}
	}
	if err := release.Close(); err != nil {
		t.Fatal(err)
	}
	if err := zipped.Close(); err != nil {
		t.Fatal(err)
	}
	return buffer.Bytes()
}

// The file of the declared executable path in a release of Windows is the path with .exe, and in a release of another platform
// the path itself (the Rust registry test of the same name).
// contract: cli.plugin.sidecar-release-holds-the-file-of-its-platform
func TestASidecarReleaseHoldsTheFileOfItsPlatform(t *testing.T) {
	declaration := `{"executable": "build/worker", "replay": {"executable": "build/replay"}}`
	windows := sidecarRelease(t, map[string]string{"sidecar.json": declaration, "build/worker.exe": "w", "build/replay.exe": "r"})
	unix := sidecarRelease(t, map[string]string{"sidecar.json": declaration, "build/worker": "w", "build/replay": "r"})
	for _, platform := range []string{"windows-x64", "windows-arm64"} {
		if err := checkSidecarRelease(windows, platform); err != nil {
			t.Errorf("the release of %s with the .exe files was refused: %v", platform, err)
		}
		err := checkSidecarRelease(unix, platform)
		if err == nil || err.Error() != "sidecar.json: executable build/worker.exe is not in the release" {
			t.Errorf("the release of %s without the .exe files answered %v", platform, err)
		}
	}
	for _, platform := range []string{"darwin-arm64", "linux-x64"} {
		if err := checkSidecarRelease(unix, platform); err != nil {
			t.Errorf("the release of %s was refused: %v", platform, err)
		}
		err := checkSidecarRelease(windows, platform)
		if err == nil || err.Error() != "sidecar.json: executable build/worker is not in the release" {
			t.Errorf("the release of %s with only .exe files answered %v", platform, err)
		}
	}
}

// A declared executable path that ends with .exe is refused for every member that holds one (the Rust registry test of the same
// name).
// contract: cli.plugin.declared-executable-names-no-exe
func TestADeclaredExecutablePathWithExeIsRefused(t *testing.T) {
	cases := map[string]string{
		`{"executable": "build/worker.exe"}`:                                                           "sidecar.json: executable build/worker.exe names the extension .exe, which Windows adds",
		`{"executable": "build/worker", "replay": {"executable": "build/replay.EXE"}}`:                 "sidecar.json: replay.executable build/replay.EXE names the extension .exe, which Windows adds",
		`{"executable": "build/worker", "helpers": [{"name": "h", "executable": "build/helper.Exe"}]}`: "sidecar.json: helpers[0].executable build/helper.Exe names the extension .exe, which Windows adds",
	}
	for declaration, want := range cases {
		release := sidecarRelease(t, map[string]string{"sidecar.json": declaration, "build/worker.exe": "w", "build/worker.exe.exe": "w"})
		if err := checkSidecarRelease(release, "windows-x64"); err == nil || err.Error() != want {
			t.Errorf("%s answered %v, want %s", declaration, err, want)
		}
	}
}
