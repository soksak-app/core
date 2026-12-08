package tests

// Checks the candidate selection and the release preparation of the application update
// (docs/spec/installation.md#application-update).

import (
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strings"
	"sync"
	"sync/atomic"
	"testing"

	"github.com/soksak-app/core/packages/sok/go/src"
	"github.com/soksak-app/core/packages/sok/go/src/platform"
	testplatform "github.com/soksak-app/core/packages/sok/go/tests/platform"
	"github.com/soksak-app/core/packages/sok/go/tests/support"
)

// requireBundles skips a test of an operation on applications when the platform does not implement it.
func requireBundles(t *testing.T) {
	t.Helper()
	current, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	if _, err := current.BundleVersion(t.TempDir()); err != nil && strings.Contains(err.Error(), "not implemented on ") {
		t.Skip(err.Error())
	}
}

// requireWaits skips a test that waits for the end of a real process when the platform implements no applications or no
// wait. The probe gives pid 0, which no wait blocks on.
func requireWaits(t *testing.T) {
	t.Helper()
	requireBundles(t)
	current, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	if err := current.WaitProcessEnd(0); err != nil && strings.Contains(err.Error(), "not implemented on ") {
		t.Skip(err.Error())
	}
}

// coreIndex builds a checked index that lists the given core versions, each with a release for the key.
func coreIndex(t *testing.T, key string, revoked []string, versions ...string) *sok.Index {
	t.Helper()
	index := &sok.Index{Format: 1, Core: &sok.RegistryCore{}}
	for _, version := range versions {
		index.Core.Versions = append(index.Core.Versions, sok.CoreRelease{
			Version:  version,
			Releases: map[string]sok.Release{key: {URL: "file:///releases/" + version + ".zip", SHA256: strings.Repeat("a", 64)}},
		})
	}
	for _, version := range revoked {
		index.Revoked.Core = append(index.Revoked.Core, sok.RevokedCore{Version: version, Reason: "broken"})
	}
	return index
}

// contract: app-update.state.selects-the-candidate
func TestTheCandidateIsTheNewestListedCoreAfterTheRunningOneWithARelease(t *testing.T) {
	const key = "darwin-arm64-wailsv3"
	cases := []struct {
		name    string
		index   *sok.Index
		running string
		want    string
	}{
		{"the newest version", coreIndex(t, key, nil, "0.0.8", "0.0.9", "0.0.10"), "0.0.8", "0.0.10"},
		{"a revoked version is skipped", coreIndex(t, key, []string{"0.0.10"}, "0.0.9", "0.0.10"), "0.0.8", "0.0.9"},
		{"the running version is not an update", coreIndex(t, key, nil, "0.0.8"), "0.0.8", ""},
		{"an older version is not an update", coreIndex(t, key, nil, "0.0.7"), "0.0.8", ""},
		{"a version without a release for the key is skipped", coreIndex(t, "darwin-arm64-tauriv2", nil, "0.0.9"), "0.0.8", ""},
		{"an index without core lists none", &sok.Index{Format: 1}, "0.0.8", ""},
	}
	for _, c := range cases {
		got := sok.CoreUpdateCandidate(c.index, c.running, key)
		switch {
		case c.want == "" && got != nil:
			t.Fatalf("%s: the candidate is %s", c.name, got.Version)
		case c.want != "" && (got == nil || got.Version != c.want):
			t.Fatalf("%s: the candidate is %+v, want %s", c.name, got, c.want)
		}
	}
	got := sok.CoreUpdateCandidate(coreIndex(t, key, nil, "0.0.9"), "0.0.8", key)
	if got.Release.URL != "file:///releases/0.0.9.zip" || got.Release.SHA256 != strings.Repeat("a", 64) {
		t.Fatalf("the candidate release is %+v", got.Release)
	}
}

// bundleZip writes the release of an application of the platform that declares the version, and returns its path and sha256.
func bundleZip(t *testing.T, version string) (path, sum string) {
	t.Helper()
	// The executable of the application is the tracked fixture file, whose presence the tests read.
	executable, err := os.ReadFile(filepath.Join("fixtures", "bundle", "soksak"))
	if err != nil {
		t.Fatal(err)
	}
	release, err := testplatform.Release(map[string]string{
		testplatform.DeclarationPath:           testplatform.VersionDeclaration(version),
		testplatform.ExecutablePath("wailsv3"): string(executable),
	})
	if err != nil {
		t.Fatal(err)
	}
	path = filepath.Join(t.TempDir(), "soksak-"+version+"-wailsv3."+testplatform.ReleaseExtension)
	if err := os.WriteFile(path, release, 0o644); err != nil {
		t.Fatal(err)
	}
	hash := sha256.Sum256(release)
	return path, hex.EncodeToString(hash[:])
}

// contract: app-update.stage.verifies-and-extracts
func TestStagingChecksTheHashExtractsTheBundleAndChecksItsVersion(t *testing.T) {
	requireBundles(t)
	config := t.TempDir()
	path, sum := bundleZip(t, "0.0.9")
	update := &sok.AppUpdate{Version: "0.0.9", Release: sok.Release{URL: support.FileURL(path), SHA256: sum}}
	bundle, err := sok.StageAppUpdate(config, update)
	if err != nil {
		t.Fatal(err)
	}
	if want := filepath.Join(config, "updates", "0.0.9", testplatform.Application); bundle != want {
		t.Fatalf("bundle %s, want %s", bundle, want)
	}
	if _, err := os.Stat(filepath.Join(bundle, filepath.FromSlash(testplatform.ExecutablePath("wailsv3")))); err != nil {
		t.Fatal(err)
	}
	// A staged folder that exists is replaced, so staging twice leaves one bundle.
	if err := os.WriteFile(filepath.Join(config, "updates", "0.0.9", "stale"), []byte("x"), 0o644); err != nil {
		t.Fatal(err)
	}
	if _, err := sok.StageAppUpdate(config, update); err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(filepath.Join(config, "updates", "0.0.9", "stale")); !os.IsNotExist(err) {
		t.Fatalf("a second staging kept the earlier folder: %v", err)
	}
}

// contract: app-update.stage.rejects-a-wrong-release
func TestStagingRejectsAWrongHashAndAWrongBundleVersion(t *testing.T) {
	requireBundles(t)
	config := t.TempDir()
	path, sum := bundleZip(t, "0.0.9")
	wrongHash := &sok.AppUpdate{Version: "0.0.9", Release: sok.Release{URL: support.FileURL(path), SHA256: strings.Repeat("0", 64)}}
	if _, err := sok.StageAppUpdate(config, wrongHash); err == nil || !strings.Contains(err.Error(), "has sha256 "+sum) {
		t.Fatalf("a wrong hash: %v", err)
	}
	other, otherSum := bundleZip(t, "0.0.8")
	wrongVersion := &sok.AppUpdate{Version: "0.0.9", Release: sok.Release{URL: support.FileURL(other), SHA256: otherSum}}
	if _, err := sok.StageAppUpdate(config, wrongVersion); err == nil || !strings.Contains(err.Error(), "version is 0.0.8, not 0.0.9") {
		t.Fatalf("a wrong bundle version: %v", err)
	}
	if _, err := os.Stat(filepath.Join(config, "updates", "0.0.9")); !os.IsNotExist(err) {
		t.Fatalf("a rejected release left a staged folder: %v", err)
	}
	missing := &sok.AppUpdate{Version: "0.0.9", Release: sok.Release{URL: support.FileURL(filepath.Join(t.TempDir(), "none.zip")), SHA256: sum}}
	if _, err := sok.StageAppUpdate(config, missing); err == nil {
		t.Fatal("a missing release was staged")
	}
}

// bundleFixture writes a folder that is an application of the platform and whose declaration file holds text. The name has no
// extension; the application form of the platform adds the one it needs.
func bundleFixture(t *testing.T, parent, name, text string) string {
	t.Helper()
	bundle := filepath.Join(parent, testplatform.ApplicationName(name))
	declaration := testplatform.Declaration(bundle)
	if err := os.MkdirAll(filepath.Dir(declaration), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(declaration, []byte(text), 0o644); err != nil {
		t.Fatal(err)
	}
	return bundle
}

// declarationText reads the declaration file of an application.
func declarationText(bundle string) string {
	data, err := os.ReadFile(testplatform.Declaration(bundle))
	if err != nil {
		return "unreadable: " + err.Error()
	}
	return string(data)
}

// endingProcess starts a process that ends when its standard input closes, and returns its pid and a function that
// closes that input and returns when cmd.Wait of the process returned. The process has no end of its own in time, so its
// end is the event of the test. The test does not judge the state of the process at the start of the bundle: the
// operations wait through the platform, and their order is the property of
// TestTheUpdateAndTheRelaunchWaitForTheEndOfTheWaitOfThePlatform.
func endingProcess(t *testing.T) (int, func()) {
	t.Helper()
	command := exec.Command("cat")
	input, err := command.StdinPipe()
	if err != nil {
		t.Fatal(err)
	}
	if err := command.Start(); err != nil {
		t.Fatal(err)
	}
	var once sync.Once
	end := func() {
		once.Do(func() {
			if err := input.Close(); err != nil {
				t.Errorf("close the input of the process: %v", err)
			}
			if err := command.Wait(); err != nil {
				t.Errorf("the process ended with %v", err)
			}
		})
	}
	t.Cleanup(end)
	return command.Process.Pid, end
}

// contract: app-update.replace.replaces-the-bundle-after-the-process-ended
func TestTheBundleIsReplacedAfterTheProcessEndedAndTheApplicationStarts(t *testing.T) {
	requireWaits(t)
	parent := t.TempDir()
	target := bundleFixture(t, parent, "soksak", "old")
	staged := bundleFixture(t, filepath.Join(parent, "updates", "0.0.9"), "soksak", "new")
	pid, end := endingProcess(t)
	var started []string
	open := func(bundle string, arguments []string) error {
		if text := declarationText(bundle); text != "new" {
			t.Errorf("the started bundle holds %q", text)
		}
		started = append(started, bundle+" "+strings.Join(arguments, " "))
		return nil
	}
	done := make(chan error, 1)
	go func() {
		done <- sok.ReplaceApp(sok.ReplaceOptions{PID: pid, Bundle: staged, Target: target, Arguments: []string{"--config-dir", "/config"}}, open)
	}()
	end()
	if err := <-done; err != nil {
		t.Fatal(err)
	}
	if want := []string{target + " --config-dir /config"}; !slices.Equal(started, want) {
		t.Fatalf("started %v, want %v", started, want)
	}
	for _, gone := range []string{target + ".previous", target + ".new", staged} {
		if _, err := os.Stat(gone); !os.IsNotExist(err) {
			t.Fatalf("%s is left (%v)", gone, err)
		}
	}
}

// contract: app-update.replace.restores-the-bundle-when-the-start-fails
func TestTheEarlierBundleStartsAgainWhenTheNewOneFailsToStart(t *testing.T) {
	requireBundles(t)
	parent := t.TempDir()
	target := bundleFixture(t, parent, "soksak", "old")
	staged := bundleFixture(t, parent, "staged", "new")
	// The wait is not the subject of this test, so the platform wait returns at once and the sequence of moves runs on every
	// platform that implements the applications.
	waitedPlatform(t)
	pid := 1234
	var texts []string
	open := func(bundle string, arguments []string) error {
		texts = append(texts, declarationText(bundle))
		if len(texts) == 1 {
			return errors.New("the application cannot start")
		}
		return nil
	}
	err := sok.ReplaceApp(sok.ReplaceOptions{PID: pid, Bundle: staged, Target: target}, open)
	if err == nil || !strings.Contains(err.Error(), "the application cannot start") {
		t.Fatalf("the error is %v", err)
	}
	if !slices.Equal(texts, []string{"new", "old"}) {
		t.Fatalf("the started bundles held %v, want the new one and then the earlier one", texts)
	}
	if text := declarationText(target); text != "old" {
		t.Fatalf("the target holds %q", text)
	}
}

// contract: app-update.replace.refuses-before-it-changes-anything
func TestTheReplacementRefusesWhatIsNotABundle(t *testing.T) {
	requireBundles(t)
	parent := t.TempDir()
	staged := bundleFixture(t, parent, "staged", "new")
	pid, end := endingProcess(t)
	defer end()
	open := func(string, []string) error { t.Fatal("the application started"); return nil }
	notBundle := filepath.Join(parent, "plain")
	if err := os.MkdirAll(notBundle, 0o755); err != nil {
		t.Fatal(err)
	}
	target := bundleFixture(t, parent, "a", "old")
	for name, options := range map[string]sok.ReplaceOptions{
		"a target that is not a bundle": {PID: pid, Bundle: staged, Target: notBundle},
		"a missing bundle":              {PID: pid, Bundle: filepath.Join(parent, testplatform.ApplicationName("none")), Target: target},
		"the same bundle":               {PID: pid, Bundle: staged, Target: staged},
	} {
		// The refusal comes before the wait for the running process, so it answers while that process runs.
		if err := sok.ReplaceApp(options, open); err == nil {
			t.Fatalf("%s was accepted", name)
		}
	}
	if text := declarationText(target); text != "old" {
		t.Fatalf("the target holds %q", text)
	}
}

// The update waits for the exit event of the process and has no limit of its own: the test ends the process it controls, and
// the replacement then starts the application after the exit. The exit is order-insensitive, so an exit before the wait
// began ends it the same way.
// contract: app-update.replace.refuses-before-it-changes-anything
func TestTheReplacementWaitsForTheExitWithoutALimit(t *testing.T) {
	requireWaits(t)
	parent := t.TempDir()
	target := bundleFixture(t, parent, "soksak", "old")
	staged := bundleFixture(t, filepath.Join(parent, "updates", "0.0.9"), "soksak", "new")
	pid, end := endingProcess(t)
	starts := 0
	open := func(string, []string) error {
		starts++
		return nil
	}
	done := make(chan error, 1)
	go func() {
		done <- sok.ReplaceApp(sok.ReplaceOptions{PID: pid, Bundle: staged, Target: target}, open)
	}()
	end()
	if err := <-done; err != nil {
		t.Fatal(err)
	}
	if starts != 1 {
		t.Fatalf("the application started %d times, want 1", starts)
	}
}

// contract: app-relaunch.starts-the-same-bundle-in-the-background-after-the-process-ended
func TestTheRelaunchStartsTheSameBundleInTheBackgroundAfterTheProcessEnded(t *testing.T) {
	requireWaits(t)
	target := bundleFixture(t, t.TempDir(), "soksak", "same")
	pid, end := endingProcess(t)
	var started []string
	open := func(bundle string, arguments []string, activate bool) error {
		started = append(started, fmt.Sprintf("%s %s activate=%v", bundle, strings.Join(arguments, " "), activate))
		return nil
	}
	done := make(chan error, 1)
	go func() {
		done <- sok.RelaunchApp(sok.RelaunchOptions{PID: pid, Target: target, Arguments: []string{"--config-dir", "/config"}}, open)
	}()
	end()
	if err := <-done; err != nil {
		t.Fatal(err)
	}
	if want := []string{target + " --config-dir /config activate=false"}; !slices.Equal(started, want) {
		t.Fatalf("started %v, want %v", started, want)
	}
	if text := declarationText(target); text != "same" {
		t.Fatalf("the target holds %q", text)
	}
}

// contract: app-relaunch.refuses-a-folder-that-is-not-a-bundle-and-waits-for-the-exit
func TestTheRelaunchRefusesAFolderThatIsNotABundleAndWaitsForTheExit(t *testing.T) {
	requireWaits(t)
	parent := t.TempDir()
	pid, end := endingProcess(t)
	plain := filepath.Join(parent, "plain")
	if err := os.MkdirAll(plain, 0o755); err != nil {
		t.Fatal(err)
	}
	refuse := func(string, []string, bool) error { t.Fatal("the application started"); return nil }
	err := sok.RelaunchApp(sok.RelaunchOptions{PID: pid, Target: plain}, refuse)
	if err == nil || err.Error() != "application relaunch: the target "+plain+" is not an application bundle" {
		t.Fatalf("the error is %v", err)
	}
	target := bundleFixture(t, parent, "soksak", "same")
	// The test ends the process it controls; the relaunch then starts the bundle after the exit.
	starts := 0
	open := func(string, []string, bool) error {
		starts++
		return nil
	}
	done := make(chan error, 1)
	go func() {
		done <- sok.RelaunchApp(sok.RelaunchOptions{PID: pid, Target: target}, open)
	}()
	end()
	if err := <-done; err != nil {
		t.Fatal(err)
	}
	if starts != 1 {
		t.Fatalf("the application started %d times, want 1", starts)
	}
}

// waitedPlatform is a platform whose process wait records that it was entered and that it returned.
func waitedPlatform(t *testing.T) (entered, returned *atomic.Bool) {
	t.Helper()
	previous, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	entered, returned = new(atomic.Bool), new(atomic.Bool)
	platform.Register(processWaitPlatform{Platform: previous, wait: func(int) error {
		entered.Store(true)
		returned.Store(true)
		return nil
	}})
	t.Cleanup(func() { platform.Register(previous) })
	return entered, returned
}

// The update and the relaunch give the platform wait only the PID, so they take no time limit. The start of the
// application checks that the wait of the platform was entered and returned, so an operation that does not wait fails
// at its start.
// contract: app-update.replace.refuses-before-it-changes-anything
// contract: app-relaunch.refuses-a-folder-that-is-not-a-bundle-and-waits-for-the-exit
func TestTheUpdateAndTheRelaunchWaitForTheEndOfTheWaitOfThePlatform(t *testing.T) {
	requireBundles(t)
	for _, operation := range []string{"update", "relaunch"} {
		t.Run(operation, func(t *testing.T) {
			parent := t.TempDir()
			target := bundleFixture(t, parent, "soksak", "old")
			staged := bundleFixture(t, filepath.Join(parent, "updates", "0.0.9"), "soksak", "new")
			entered, returned := waitedPlatform(t)
			check := func() {
				if !entered.Load() || !returned.Load() {
					t.Errorf("the application started before the wait of the platform (entered %v, returned %v)", entered.Load(), returned.Load())
				}
			}
			var err error
			if operation == "update" {
				err = sok.ReplaceApp(sok.ReplaceOptions{PID: 1234, Bundle: staged, Target: target}, func(string, []string) error {
					check()
					return nil
				})
			} else {
				err = sok.RelaunchApp(sok.RelaunchOptions{PID: 1234, Target: target}, func(string, []string, bool) error {
					check()
					return nil
				})
			}
			if err != nil {
				t.Fatal(err)
			}
		})
	}
}
