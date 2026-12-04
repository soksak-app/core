package sok

// Selects the candidate of an application update and prepares its release
// (docs/spec/installation.md#application-update).

import (
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"

	"github.com/soksak-app/core/packages/sok/go/src/platform"
)

// AppUpdate is the candidate of an application update: a core version that the registry index lists and its release.
type AppUpdate struct {
	Version string  `json:"version"`
	Release Release `json:"release"`
}

// AppUpdateState is the version of the running core and the candidate, or nil when none is available.
type AppUpdateState struct {
	Version   string     `json:"version"`
	Available *AppUpdate `json:"available"`
}

// CoreUpdateCandidate selects the newest version of `core` that is newer than the running core, is not revoked and has
// a release for key, `<platform>-<host>`; it is nil when there is none.
func CoreUpdateCandidate(index *Index, running, key string) *AppUpdate {
	if index.Core == nil {
		return nil
	}
	var best *AppUpdate
	for _, item := range index.Core.Versions {
		release, ok := item.Releases[key]
		if !ok || !newer(item.Version, running) {
			continue
		}
		if revoked := func() bool {
			for _, withdrawn := range index.Revoked.Core {
				if withdrawn.Version == item.Version {
					return true
				}
			}
			return false
		}(); revoked {
			continue
		}
		if best == nil || newer(item.Version, best.Version) {
			best = &AppUpdate{Version: item.Version, Release: release}
		}
	}
	return best
}

// ReadAppUpdateState reads the registry index and returns the candidate for key. A configuration directory without a
// registry fails with the error of readRegistry.
func ReadAppUpdateState(configDir, running, key string) (*AppUpdateState, error) {
	index, err := readRegistry(configDir)
	if err != nil {
		return nil, err
	}
	return &AppUpdateState{Version: running, Available: CoreUpdateCandidate(index, running, key)}, nil
}

// StageAppUpdate downloads the release of the candidate, checks its sha256, extracts it into `<configDir>/updates/<version>/`
// after removing that folder, checks that the folder holds one application of the platform whose version is the version, and
// returns the path of the application (docs/spec/installation.md#application-forms). A failure removes the folder.
func StageAppUpdate(configDir string, update *AppUpdate) (string, error) {
	where := "application update " + update.Version
	data, err := readRelease(where, update.Release)
	if err != nil {
		return "", err
	}
	folder := filepath.Join(configDir, "updates", update.Version)
	if err := os.RemoveAll(folder); err != nil {
		return "", fmt.Errorf("%s: %w", where, err)
	}
	if err := os.MkdirAll(folder, 0o755); err != nil {
		return "", fmt.Errorf("%s: %w", where, err)
	}
	fail := func(err error) (string, error) {
		if removed := os.RemoveAll(folder); removed != nil {
			err = fmt.Errorf("%w; the staged folder was not removed: %v", err, removed)
		}
		return "", fmt.Errorf("%s: %w", where, err)
	}
	current, err := platform.Current()
	if err != nil {
		return fail(err)
	}
	release := filepath.Join(folder, "release")
	if err := os.WriteFile(release, data, 0o644); err != nil {
		return fail(err)
	}
	if err := current.ExtractBundle(release, folder); err != nil {
		return fail(err)
	}
	if err := os.Remove(release); err != nil {
		return fail(err)
	}
	entries, err := os.ReadDir(folder)
	if err != nil {
		return fail(err)
	}
	var bundles []string
	for _, entry := range entries {
		path := filepath.Join(folder, entry.Name())
		bundle, err := current.IsBundle(path)
		if err != nil {
			return fail(err)
		}
		if bundle {
			bundles = append(bundles, path)
		}
	}
	if len(bundles) != 1 {
		return fail(fmt.Errorf("the release holds %d application bundles, not one", len(bundles)))
	}
	got, err := current.BundleVersion(bundles[0])
	if err != nil {
		return fail(err)
	}
	if got != update.Version {
		return fail(fmt.Errorf("the bundle version is %s, not %s", got, update.Version))
	}
	return bundles[0], nil
}

// ReplaceOptions are the arguments of `sok app update`.
type ReplaceOptions struct {
	// PID is the process of the application that quits for the update.
	PID int
	// Bundle is the staged bundle of the new version, and Target is the bundle that the application runs from.
	Bundle, Target string
	// Arguments are the arguments of the application that starts again.
	Arguments []string
}

// ReplaceApp replaces the bundle Target with Bundle after the process PID has ended and starts the application through
// open (docs/spec/installation.md#application-update). It copies the new bundle beside the target first, so a failure
// before the move leaves the target as it was, and it restores the earlier bundle and starts it when the new one cannot
// start.
func ReplaceApp(options ReplaceOptions, open func(bundle string, arguments []string) error) error {
	current, err := platform.Current()
	if err != nil {
		return err
	}
	for _, check := range []struct{ name, path string }{{"bundle", options.Bundle}, {"target", options.Target}} {
		bundle, err := current.IsBundle(check.path)
		if err != nil {
			return fmt.Errorf("application update: %w", err)
		}
		if !bundle {
			return fmt.Errorf("application update: the %s %s is not an application bundle", check.name, check.path)
		}
	}
	if filepath.Clean(options.Bundle) == filepath.Clean(options.Target) {
		return fmt.Errorf("application update: the bundle and the target are the same folder %s", options.Target)
	}
	// The wait has no limit: the operating system reports the exit of the process.
	if err := current.WaitProcessEnd(options.PID); err != nil {
		return fmt.Errorf("application update: %w", err)
	}
	next, previous := options.Target+".new", options.Target+".previous"
	for _, stale := range []string{next, previous} {
		if err := os.RemoveAll(stale); err != nil {
			return fmt.Errorf("application update: %w", err)
		}
	}
	if err := current.CopyBundle(options.Bundle, next); err != nil {
		return errors.Join(fmt.Errorf("application update: copy the bundle: %w", err), os.RemoveAll(next))
	}
	if err := os.Rename(options.Target, previous); err != nil {
		return errors.Join(fmt.Errorf("application update: move the target aside: %w", err), os.RemoveAll(next))
	}
	if err := os.Rename(next, options.Target); err != nil {
		return errors.Join(fmt.Errorf("application update: move the new bundle: %w", err), os.Rename(previous, options.Target), os.RemoveAll(next))
	}
	if err := open(options.Target, options.Arguments); err != nil {
		restored := errors.Join(os.RemoveAll(options.Target), os.Rename(previous, options.Target))
		if restored == nil {
			restored = open(options.Target, options.Arguments)
		}
		return errors.Join(fmt.Errorf("application update: start the new bundle: %w", err), restored)
	}
	return errors.Join(os.RemoveAll(previous), os.RemoveAll(options.Bundle))
}

// RelaunchOptions are the arguments of `sok app relaunch`.
type RelaunchOptions struct {
	// PID is the process of the application that quits for the relaunch.
	PID int
	// Target is the bundle that the application runs from and starts again from.
	Target string
	// Arguments are the arguments of the application that starts again.
	Arguments []string
}

// RelaunchApp starts the application bundle Target again with its arguments after the process PID has ended
// (docs/spec/endpoint.md#diagnostic-builds). It starts the application without activating it, so the new process does
// not take the focus from the application that the person uses.
func RelaunchApp(options RelaunchOptions, open func(bundle string, arguments []string, activate bool) error) error {
	current, err := platform.Current()
	if err != nil {
		return err
	}
	bundle, err := current.IsBundle(options.Target)
	if err != nil {
		return fmt.Errorf("application relaunch: %w", err)
	}
	if !bundle {
		return fmt.Errorf("application relaunch: the target %s is not an application bundle", options.Target)
	}
	// The wait has no limit: the operating system reports the exit of the process.
	if err := current.WaitProcessEnd(options.PID); err != nil {
		return fmt.Errorf("application relaunch: %w", err)
	}
	if err := open(options.Target, options.Arguments, false); err != nil {
		return fmt.Errorf("application relaunch: start the bundle: %w", err)
	}
	return nil
}

// runApp runs `sok app update --wait <pid> --bundle <path> --target <path> [-- <argument>...]` and
// `sok app relaunch --wait <pid> --target <path> [-- <argument>...]`.
func runApp(args []string, stdout io.Writer) error {
	if len(args) == 0 || (args[0] != "update" && args[0] != "relaunch") {
		return usage("unknown command: app %s", strings.Join(args, " "))
	}
	relaunch := args[0] == "relaunch"
	args = args[1:]
	var arguments []string
	if at := slices.Index(args, "--"); at >= 0 {
		args, arguments = args[:at], args[at+1:]
	}
	parsed, err := parse(args)
	if err != nil {
		return err
	}
	if len(parsed.positionals) > 0 {
		return usage("unexpected argument %s", parsed.positionals[0])
	}
	wait, err := parsed.required("wait")
	if err != nil {
		return err
	}
	pid, err := strconv.Atoi(wait)
	if err != nil || pid <= 0 {
		return usage("--wait must be the pid of a process")
	}
	var bundle string
	if !relaunch {
		if bundle, err = parsed.required("bundle"); err != nil {
			return err
		}
	}
	target, err := parsed.required("target")
	if err != nil {
		return err
	}
	current, err := platform.Current()
	if err != nil {
		return err
	}
	if relaunch {
		if err := RelaunchApp(RelaunchOptions{PID: pid, Target: target, Arguments: arguments}, current.OpenApplication); err != nil {
			return err
		}
		return printJSON(stdout, map[string]string{"target": target})
	}
	open := func(bundle string, arguments []string) error { return current.OpenApplication(bundle, arguments, true) }
	if err := ReplaceApp(ReplaceOptions{PID: pid, Bundle: bundle, Target: target, Arguments: arguments}, open); err != nil {
		return err
	}
	return printJSON(stdout, map[string]string{"target": target})
}
