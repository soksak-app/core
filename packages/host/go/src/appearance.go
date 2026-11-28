package host

// The application appearance of the platform (docs/spec/hosts.md#application-appearance). One observer of the platform reports each
// change of the dark flag to the listeners of the process and announces it to the pages as the event appearance. The page reads the
// mode with the call appearance, because the platform reports a change only.

import (
	"context"
	"fmt"
	"sync"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// AppearanceReply is the answer of the call appearance and the payload of the event appearance: the mode of the system appearance,
// dark or light.
type AppearanceReply struct {
	Mode string `json:"mode"`
}

// appearanceListeners holds the listeners of the dark flag of the application appearance.
var appearanceListeners struct {
	sync.Mutex
	changed []func(dark bool)
}

// AppearanceMode returns the mode that the dark flag names.
func AppearanceMode(dark bool) string {
	if dark {
		return "dark"
	}
	return "light"
}

// SystemAppearanceDark reads whether the effective appearance of the application is dark. It fails when the application is not started.
func SystemAppearanceDark() (bool, error) {
	current, err := platform.Current()
	if err != nil {
		return false, err
	}
	return current.ApplicationAppearanceDark()
}

// WatchSystemAppearance adds changed to the listeners of the dark flag. The observer of the platform is started once by the host, so
// a listener only receives the changes that the host delivers after its registration.
func WatchSystemAppearance(changed func(dark bool)) error {
	appearanceListeners.Lock()
	defer appearanceListeners.Unlock()
	appearanceListeners.changed = append(appearanceListeners.changed, changed)
	return nil
}

// Appearance answers the mode of the application appearance (docs/spec/hosts.md#application-appearance).
func (h *Host) Appearance(ctx context.Context) (AppearanceReply, error) {
	// The platform is set by the start of the application; a host without it has no application appearance to read.
	if system == nil {
		return AppearanceReply{}, fmt.Errorf("appearance: the application is not started")
	}
	dark, err := system.ApplicationAppearanceDark()
	if err != nil {
		return AppearanceReply{}, fmt.Errorf("appearance: %w", err)
	}
	return AppearanceReply{Mode: AppearanceMode(dark)}, nil
}

// setupAppearance starts the observer of the application appearance on the UI thread once the application started. A failure ends the
// start (docs/spec/hosts.md#process-lifecycle).
func setupAppearance(host *Host) func() {
	return func() {
		mainThreadStep(func() {
			if err := system.WatchAppearance(func(dark bool) { host.notifyAppearance(dark) }); err != nil {
				fatalError("appearance", err)
			}
		})
	}
}

// notifyAppearance gives the dark flag to each listener of the process and announces the mode to every window as the event appearance.
func (h *Host) notifyAppearance(dark bool) {
	appearanceListeners.Lock()
	listeners := append([]func(dark bool){}, appearanceListeners.changed...)
	appearanceListeners.Unlock()
	for _, changed := range listeners {
		changed(dark)
	}
	h.announceToWindows("appearance", AppearanceReply{Mode: AppearanceMode(dark)})
}
