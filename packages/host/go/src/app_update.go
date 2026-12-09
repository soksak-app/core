package host

// The host calls of the application update (docs/spec/installation.md#application-update).

import (
	"context"
	"encoding/json"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strconv"
	"strings"
	"sync"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/routine"
	sok "github.com/soksak-app/core/packages/sok/go/src"
	sokplatform "github.com/soksak-app/core/packages/sok/go/src/platform"
)

// ReadAppUpdateState reads the registry index and returns the candidate of an application that runs core version
// running for the release key. A configuration directory without a registry, such as the directory of a new instance, offers no
// candidate: the state has no available update, and the host stores the info record `application update: no registry is
// configured`, as the update of the plugins at start does (docs/spec/installation.md#application-update).
func ReadAppUpdateState(configDir, running, key string) (*sok.AppUpdateState, error) {
	configured, err := sok.RegistryConfigured(configDir)
	if err != nil {
		return nil, err
	}
	if !configured {
		LogInfo("application update", "no registry is configured")
		return &sok.AppUpdateState{Version: running}, nil
	}
	return sok.ReadAppUpdateState(configDir, running, key)
}

// StageAppUpdate prepares the candidate of the running executable: it fails when version is not the candidate for key, so the
// host stages only the version that the registry index offers now.
func StageAppUpdate(configDir, running, key, version string) (string, error) {
	state, err := ReadAppUpdateState(configDir, running, key)
	if err != nil {
		return "", err
	}
	if state.Available == nil || state.Available.Version != version {
		return "", fmt.Errorf("application update: %s is not the candidate of core %s", version, running)
	}
	return sok.StageAppUpdate(configDir, state.Available)
}

// appUpdateKey is the key of the core release of this application: its platform and host.
func appUpdateKey() (string, error) {
	platform, err := sok.CurrentPlatform()
	if err != nil {
		return "", err
	}
	return platform + "-" + framework.ApplicationName(), nil
}

// AppUpdateStageRequest is the argument of the appUpdateStage call.
type AppUpdateStageRequest struct {
	Version string `json:"version"`
}

// AppUpdateStaged is the answer of appUpdateStage.
type AppUpdateStaged struct {
	Bundle string `json:"bundle"`
}

// appUpdateStaging allows one preparation at a time.
var appUpdateStaging sync.Mutex

// AppUpdateState is the page's appUpdateState call.
func (h *Host) AppUpdateState(ctx context.Context) (sok.AppUpdateState, error) {
	key, err := appUpdateKey()
	if err != nil {
		return sok.AppUpdateState{}, err
	}
	return answered(ReadAppUpdateState(h.configDir, sok.CoreVersion, key))
}

// answered is the value of an answer that is never null (docs/spec/host-calls.json): a read that gives no value is an error, not a
// null answer.
func answered[T any](value *T, err error) (T, error) {
	var zero T
	if err != nil {
		return zero, err
	}
	if value == nil {
		return zero, fmt.Errorf("the host has no %T to answer", zero)
	}
	return *value, nil
}

// AppUpdateStage is the page's appUpdateStage call: it downloads, checks and extracts the release of the candidate.
func (h *Host) AppUpdateStage(ctx context.Context, requestJSON json.RawMessage) (AppUpdateStaged, error) {
	request, err := argument[AppUpdateStageRequest]("request", requestJSON)
	if err != nil {
		return AppUpdateStaged{}, err
	}
	key, err := appUpdateKey()
	if err != nil {
		return AppUpdateStaged{}, err
	}
	if !appUpdateStaging.TryLock() {
		return AppUpdateStaged{}, fmt.Errorf("application update: another update is being prepared")
	}
	defer appUpdateStaging.Unlock()
	bundle, err := StageAppUpdate(h.configDir, sok.CoreVersion, key, request.Version)
	if err != nil {
		return AppUpdateStaged{}, err
	}
	return AppUpdateStaged{Bundle: bundle}, nil
}

// PrepareAppUpdateStart checks the staged application and prepares the command that replaces the application that the person
// keeps: the original bundle when macOS runs the application from a copy of App Translocation, and the running application
// otherwise (docs/spec/installation.md#application-forms). sok runs from a copy under updates/ of the configuration directory,
// because the application that holds the running sok is replaced. The bundle must be a staged application under that folder,
// and the executable must run from an application; the arguments are those of the application that starts again.
func PrepareAppUpdateStart(configDir, executable, bundle string, pid int, arguments []string) (*exec.Cmd, error) {
	updates := filepath.Join(configDir, "updates")
	relative, err := filepath.Rel(updates, bundle)
	if err != nil || relative == "." || !filepath.IsLocal(relative) {
		return nil, fmt.Errorf("application update: %s is not a staged bundle under %s", bundle, updates)
	}
	applications, err := sokplatform.Current()
	if err != nil {
		return nil, fmt.Errorf("application update: %w", err)
	}
	staged, err := applications.IsBundle(bundle)
	if err != nil {
		return nil, fmt.Errorf("application update: %w", err)
	}
	if !staged {
		return nil, fmt.Errorf("application update: %s is not an application bundle", bundle)
	}
	running, err := applications.ExecutableBundle(executable)
	if err != nil {
		return nil, fmt.Errorf("application update: %w", err)
	}
	if running == "" {
		return nil, fmt.Errorf("application update: %s does not run from an application bundle", executable)
	}
	current, err := platform.Current()
	if err != nil {
		return nil, fmt.Errorf("application update: %w", err)
	}
	target, err := current.BundleOriginalPath(running)
	if err != nil {
		return nil, fmt.Errorf("application update: %s: cannot read the original location of the bundle: %w", running, err)
	}
	// sok is beside the executable of the application on every platform: in Contents/MacOS of a bundle and in the application
	// folder of Linux.
	data, err := os.ReadFile(filepath.Join(filepath.Dir(executable), "sok"))
	if err != nil {
		return nil, fmt.Errorf("application update: %w", err)
	}
	copied := filepath.Join(updates, "sok")
	if err := os.WriteFile(copied, data, 0o755); err != nil {
		return nil, fmt.Errorf("application update: %w", err)
	}
	args := []string{"app", "update", "--wait", strconv.Itoa(pid), "--bundle", bundle, "--target", target}
	if len(arguments) > 0 {
		args = append(args, "--")
		args = append(args, arguments...)
	}
	command := exec.Command(copied, args...)
	// The command outlives this process, so its failure message has no other reader than the standard error file of this run
	// (docs/spec/logging.md#files); a command without a standard error would discard it.
	command.Stderr = os.Stderr
	if err := current.NewSession(command); err != nil {
		return nil, fmt.Errorf("application update: %w", err)
	}
	return command, nil
}

// AppUpdateApplyRequest is the argument of the appUpdateApply call.
type AppUpdateApplyRequest struct {
	Bundle string `json:"bundle"`
}

// AppUpdateApply is the page's appUpdateApply call: it prepares the command that replaces the bundle and quits the
// application as host.quit does. The command starts when the quit is certain, and the persistent services keep running.
func (h *Host) AppUpdateApply(ctx context.Context, requestJSON json.RawMessage) error {
	request, err := argument[AppUpdateApplyRequest]("request", requestJSON)
	if err != nil {
		return err
	}
	executable, err := os.Executable()
	if err != nil {
		return fmt.Errorf("application update: %w", err)
	}
	command, err := PrepareAppUpdateStart(h.configDir, executable, request.Bundle, os.Getpid(), os.Args[1:])
	if err != nil {
		return err
	}
	h.mu.Lock()
	h.update = &pendingStart{command: command}
	h.mu.Unlock()
	QuitWithCause("update", HostQuitSource("update"), func() { routine.Go("quit", framework.Quit) })
	return nil
}

// StartAppUpdate starts the detached command that replaces the bundle and stores the event `host.update.start` with the pid
// of the command and its command line. The command waits for the end of this process, so the host starts it before the
// final flush of the event log, which then holds the event and the error of a start that fails.
func StartAppUpdate(command *exec.Cmd) error {
	return startDetached(command, "application update", "host.update.start")
}

// startDetached starts a detached command of the shutdown and stores the event with the pid of the command and its
// command line; subject begins the error of a start that fails.
func startDetached(command *exec.Cmd, subject, event string) error {
	if err := command.Start(); err != nil {
		return fmt.Errorf("%s: start %s: %w", subject, command.Path, err)
	}
	// events: host.update.start, host.relaunch.start
	EmitHost(LevelInfo, event, map[string]any{"pid": command.Process.Pid, "command": strings.Join(command.Args, " ")})
	return nil
}

// PrepareAppRelaunch prepares the command that starts the application again after this process pid has ended
// (docs/spec/endpoint.md#diagnostic-builds): `sok app relaunch` of the running application, which the relaunch does not
// change, with the arguments of the application. The running application and its sok are those of the platform
// (docs/spec/installation.md#application-forms).
func PrepareAppRelaunch(executable string, pid int, arguments []string) (*exec.Cmd, error) {
	applications, err := sokplatform.Current()
	if err != nil {
		return nil, fmt.Errorf("application relaunch: %w", err)
	}
	target, err := applications.ExecutableBundle(executable)
	if err != nil {
		return nil, fmt.Errorf("application relaunch: %w", err)
	}
	if target == "" {
		return nil, fmt.Errorf("application relaunch: %s does not run from an application bundle", executable)
	}
	args := []string{"app", "relaunch", "--wait", strconv.Itoa(pid), "--target", target}
	if len(arguments) > 0 {
		args = append(args, "--")
		args = append(args, arguments...)
	}
	// sok is beside the executable of the application on every platform.
	command := exec.Command(filepath.Join(filepath.Dir(executable), "sok"), args...)
	// The command outlives this process, so its failure message has no other reader than the standard error file of this run
	// (docs/spec/logging.md#files).
	command.Stderr = os.Stderr
	current, err := platform.Current()
	if err != nil {
		return nil, fmt.Errorf("application relaunch: %w", err)
	}
	if err := current.NewSession(command); err != nil {
		return nil, fmt.Errorf("application relaunch: %w", err)
	}
	return command, nil
}

// StartAppRelaunch starts the detached command of a relaunch and stores the event `host.relaunch.start` with the pid of
// the command and its command line, before the final flush of the event log as StartAppUpdate does.
func StartAppRelaunch(command *exec.Cmd) error {
	return startDetached(command, "application relaunch", "host.relaunch.start")
}

// pendingStart is the detached command that the shutdown starts: an application update or a relaunch.
type pendingStart struct {
	command  *exec.Cmd
	relaunch bool
}

// start starts the command of the pending update or relaunch and reports a start that fails.
func (p pendingStart) start() {
	if p.relaunch {
		if err := StartAppRelaunch(p.command); err != nil {
			LogError("application relaunch", err)
		}
		return
	}
	if err := StartAppUpdate(p.command); err != nil {
		LogError("application update", err)
	}
}

// takeUpdate returns the pending update or relaunch, which the shutdown starts, and clears it.
func (h *Host) takeUpdate() *pendingStart {
	h.mu.Lock()
	defer h.mu.Unlock()
	pending := h.update
	h.update = nil
	return pending
}

// cancelUpdate drops the pending update or relaunch when the quit that it began is cancelled.
func (h *Host) cancelUpdate() {
	h.mu.Lock()
	h.update = nil
	h.mu.Unlock()
}
