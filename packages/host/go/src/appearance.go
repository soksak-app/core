package host

// The application appearance of the platform (docs/spec/hosts.md): the workbench reads the dark flag and
// observes its changes through these functions.

import (
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// SystemAppearanceDark reads whether the effective appearance of the application is dark. It fails when the application is not started.
func SystemAppearanceDark() (bool, error) {
	current, err := platform.Current()
	if err != nil {
		return false, err
	}
	return current.ApplicationAppearanceDark()
}

// WatchSystemAppearance registers changed for each change of the dark flag of the application appearance. The platform calls changed on
// the worker thread, so changed only hands the flag to the caller.
func WatchSystemAppearance(changed func(dark bool)) error {
	current, err := platform.Current()
	if err != nil {
		return err
	}
	return current.WatchAppearance(changed)
}
