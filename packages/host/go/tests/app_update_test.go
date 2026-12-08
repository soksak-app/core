package host_test

import (
	"crypto/sha256"
	"encoding/hex"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
	sok "github.com/soksak-app/core/packages/sok/go/src"
	soksupport "github.com/soksak-app/core/packages/sok/go/tests/support"
)

// updateRegistry writes the release of an application of the platform of core 0.0.9, a registry index that lists it for the
// key, and a configuration directory that uses it; it returns the directory.
func updateRegistry(t *testing.T, key string) string {
	t.Helper()
	// The executable of the application is the sidecar fixture program, read through a link to it.
	fixture := t.TempDir()
	support.Fixture(t, fixture, "soksak", "exit 0\n")
	program, err := os.ReadFile(sokSystem(t).ProgramFile(filepath.Join(fixture, "soksak")))
	if err != nil {
		t.Fatal(err)
	}
	release, err := testplatform.Release(map[string]string{
		testplatform.DeclarationPath:                  testplatform.VersionDeclaration("0.0.9"),
		testplatform.ExecutablePath(sok.CoreHosts[0]): string(program),
	})
	if err != nil {
		t.Fatal(err)
	}
	releases := t.TempDir()
	zipPath := filepath.Join(releases, "soksak-0.0.9-"+key+"."+testplatform.ReleaseExtension)
	if err := os.WriteFile(zipPath, release, 0o644); err != nil {
		t.Fatal(err)
	}
	sum := sha256.Sum256(release)
	index := `{"format": 4, "plugins": [], "sidecars": [], "core": {"versions": [{"version": "0.0.9", "releases": {"` + key +
		`": {"url": "` + soksupport.FileURL(zipPath) + `", "sha256": "` + hex.EncodeToString(sum[:]) + `"}}}]}, "packs": [], "revoked": {"plugins": [], "sidecars": []}}`
	indexPath := filepath.Join(releases, "index.json")
	if err := os.WriteFile(indexPath, []byte(index), 0o644); err != nil {
		t.Fatal(err)
	}
	config := t.TempDir()
	if _, err := sok.UseRegistry(config, indexPath, sok.DefaultFetcher); err != nil {
		t.Fatal(err)
	}
	return config
}

// updateKey is the release key of the running platform and the first core host.
func updateKey(t *testing.T) string {
	t.Helper()
	platform, err := sok.CurrentPlatform()
	if err != nil {
		t.Fatal(err)
	}
	return platform + "-" + sok.CoreHosts[0]
}

// applicationFixture creates the application at path with the declaration of core 0.0.9 and returns the path.
func applicationFixture(t *testing.T, path string) string {
	t.Helper()
	declaration := testplatform.Declaration(path)
	for _, folder := range []string{filepath.Dir(declaration), testplatform.ExecutableFolder(path)} {
		if err := os.MkdirAll(folder, 0o755); err != nil {
			t.Fatal(err)
		}
	}
	if err := os.WriteFile(declaration, []byte(testplatform.VersionDeclaration("0.0.9")), 0o644); err != nil {
		t.Fatal(err)
	}
	return path
}

// contract: app-update.host.stages-only-the-candidate
func TestTheHostStagesTheCandidateAndNoOtherVersion(t *testing.T) {
	key := updateKey(t)
	config := updateRegistry(t, key)
	state, err := host.ReadAppUpdateState(config, "0.0.8", key)
	if err != nil {
		t.Fatal(err)
	}
	if state.Version != "0.0.8" || state.Available == nil || state.Available.Version != "0.0.9" {
		t.Fatalf("the state is %+v", state)
	}
	if _, err := host.StageAppUpdate(config, "0.0.8", key, "0.0.10"); err == nil || !strings.Contains(err.Error(), "0.0.10 is not the candidate") {
		t.Fatalf("a version that is not the candidate: %v", err)
	}
	bundle, err := host.StageAppUpdate(config, "0.0.8", key, "0.0.9")
	if err != nil {
		t.Fatal(err)
	}
	if want := filepath.Join(config, "updates", "0.0.9", testplatform.Application); bundle != want {
		t.Fatalf("bundle %s, want %s", bundle, want)
	}
	// The running version has no candidate, so nothing is staged for it.
	if _, err := host.StageAppUpdate(config, "0.0.9", key, "0.0.9"); err == nil || !strings.Contains(err.Error(), "0.0.9 is not the candidate") {
		t.Fatalf("the running version: %v", err)
	}
}

// contract: app-update.state.no-registry-offers-no-candidate
func TestADirectoryWithoutARegistryOffersNoCandidateAndAnInfoRecord(t *testing.T) {
	log := support.UseEventLog(t)
	key := "darwin-arm64-" + sok.CoreHosts[0]
	state, err := host.ReadAppUpdateState(t.TempDir(), "0.0.8", key)
	if err != nil {
		t.Fatalf("a directory without a registry: %v", err)
	}
	if state.Version != "0.0.8" || state.Available != nil {
		t.Fatalf("the state is %+v, want the running version and no candidate", state)
	}
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	var records []map[string]any
	for _, event := range readEventLog(t, log.Path()) {
		if fields, _ := event["fields"].(map[string]any); fields != nil && fields["where"] == "application update" {
			records = append(records, event)
		}
	}
	if len(records) != 1 || records[0]["event"] != "host.record.info" || records[0]["level"] != "info" ||
		records[0]["fields"].(map[string]any)["text"] != "no registry is configured" {
		t.Fatalf("the records of the application update are %v, want one info record", records)
	}
}

// contract: app-update.apply.starts-sok-from-a-copy-and-checks-the-bundle
func TestTheUpdateStartsSokFromACopyBesideTheUpdatesAndChecksTheStagedBundle(t *testing.T) {
	config := t.TempDir()
	running := applicationFixture(t, filepath.Join(t.TempDir(), testplatform.Application))
	executable := filepath.Join(testplatform.ExecutableFolder(running), "sok-fixture")
	support.Fixture(t, testplatform.ExecutableFolder(running), "sok", "exit 0\n")
	staged := applicationFixture(t, filepath.Join(config, "updates", "0.0.9", testplatform.Application))
	command, err := host.PrepareAppUpdateStart(config, executable, staged, 4321, []string{"--config-dir", config})
	if err != nil {
		t.Fatal(err)
	}
	copied := filepath.Join(config, "updates", sokSystem(t).ProgramFile("sok"))
	want := []string{copied, "app", "update", "--wait", "4321", "--bundle", staged, "--target", running, "--", "--config-dir", config}
	if command.Path != copied || !slices.Equal(command.Args[1:], want[1:]) {
		t.Fatalf("the command is %v, want %v", command.Args, want)
	}
	info, err := os.Stat(copied)
	if err != nil {
		t.Fatal(err)
	}
	if executable, err := sokSystem(t).ExecutableFile(copied, info); err != nil || !executable {
		t.Fatalf("the copy of sok is not executable: %v %v", info, err)
	}
	// An application outside the updates folder, a staged folder that is no application and an executable outside an application
	// are refused.
	other := applicationFixture(t, filepath.Join(t.TempDir(), testplatform.OtherApplication))
	for name, args := range map[string][3]string{
		"a bundle outside updates":             {config, executable, other},
		"a staged folder that is not a bundle": {config, executable, filepath.Join(config, "updates", "0.0.9")},
		"an application outside a bundle":      {config, filepath.Join(t.TempDir(), "sok-fixture"), staged},
	} {
		if _, err := host.PrepareAppUpdateStart(args[0], args[1], args[2], 4321, nil); err == nil {
			t.Fatalf("%s was accepted", name)
		}
	}
}

// contract: app-update.apply.records-the-detached-command
func TestTheDetachedUpdateCommandKeepsItsErrorsAndIsRecordedWhenItStarts(t *testing.T) {
	config := t.TempDir()
	running := applicationFixture(t, filepath.Join(t.TempDir(), testplatform.Application))
	executable := filepath.Join(testplatform.ExecutableFolder(running), "sok-fixture")
	support.Fixture(t, testplatform.ExecutableFolder(running), "sok", "exit 0\n")
	staged := applicationFixture(t, filepath.Join(config, "updates", "0.0.9", testplatform.Application))
	command, err := host.PrepareAppUpdateStart(config, executable, staged, 4321, nil)
	if err != nil {
		t.Fatal(err)
	}
	// The command ends after this process, so its message has no reader but the standard error file of the run.
	if command.Stderr != os.Stderr {
		t.Fatalf("the standard error of the command is %v, want the standard error of the host", command.Stderr)
	}
	log := support.StartWriter(t, config)
	startedFolder := t.TempDir()
	support.Fixture(t, startedFolder, "started", "exit 0\n")
	started := exec.Command(filepath.Join(startedFolder, "started"))
	if err := host.StartAppUpdate(started); err != nil {
		t.Fatal(err)
	}
	if err := started.Wait(); err != nil {
		t.Fatal(err)
	}
	failing := exec.Command(filepath.Join(config, "missing-sok"), "app", "update")
	if err := host.StartAppUpdate(failing); err == nil || !strings.Contains(err.Error(), "missing-sok") {
		t.Fatalf("a command that cannot start gave %v, want an error that names it", err)
	}
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	var seen []map[string]any
	for _, event := range support.ReadEvents(t, support.EventLogPath(t, config)) {
		if event["event"] == "host.update.start" {
			seen = append(seen, event["fields"].(map[string]any))
		}
	}
	if len(seen) != 1 || seen[0]["pid"] != float64(started.Process.Pid) || seen[0]["command"] != started.String() {
		t.Fatalf("host.update.start events = %v, want one for pid %d with the command line", seen, started.Process.Pid)
	}
}

// contract: app-update.apply.targets-the-original-bundle
func TestTheUpdateFailsWithoutTheOriginalBundleBeforeItCopiesSok(t *testing.T) {
	key := updateKey(t)
	config := updateRegistry(t, key)
	if _, err := host.StageAppUpdate(config, "0.0.8", key, "0.0.9"); err != nil {
		t.Fatalf("stage: %v", err)
	}
	// A running application whose location the platform cannot read fails before sok is copied.
	missing := filepath.Join(t.TempDir(), testplatform.Application)
	executable := filepath.Join(testplatform.ExecutableFolder(missing), "sok-fixture")
	staged := filepath.Join(config, "updates", "0.0.9", testplatform.Application)
	command, err := host.PrepareAppUpdateStart(config, executable, staged, 4321, nil)
	want := testplatform.UnreadableLocationError(missing, executable)
	if command != nil || err == nil || !strings.HasPrefix(err.Error(), want) {
		t.Fatalf("apply = %v, %v, want an error that begins with %q", command, err, want)
	}
	if _, err := os.Stat(filepath.Join(config, "updates", sokSystem(t).ProgramFile("sok"))); !os.IsNotExist(err) {
		t.Fatalf("the failed apply copied sok: %v", err)
	}
}
