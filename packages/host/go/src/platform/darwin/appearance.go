//go:build darwin

package darwin

// The application appearance (packages/native/src/platform/darwin/appearance.m): the effective appearance of NSApp is dark or light, and each change
// of its dark flag is delivered through the host callback appearance_changed.

import (
	"errors"
)

// appearanceReport is the function that receives each change of the dark flag. There is one watch per process, so only one is kept.
var appearanceReport func(dark bool)

func goHost_appearance_changed(dark bool) {
	appearanceReport(dark)
}

// ApplicationAppearanceDark reads the dark flag of the effective appearance of the application with
// sp_application_appearance_is_dark of packages/native. It fails when the application is not started.
func (implementation) ApplicationAppearanceDark() (bool, error) {
	var dark bool
	if !native.MainSpApplicationAppearanceIsDark(&dark) {
		return false, errors.New("the application appearance is not known (sp_application_appearance_is_dark, see the native error record)")
	}
	return dark, nil
}

// WatchAppearance installs the observer with sp_appearance_observe of packages/native. changed receives the dark flag after each change
// of it, on the worker thread. The observer does not report the flag at installation; ApplicationAppearanceDark reads it.
func (implementation) WatchAppearance(changed func(dark bool)) error {
	if appearanceReport != nil {
		return errors.New("the application appearance is already watched")
	}
	appearanceReport = changed
	if !native.MainSpAppearanceObserve() {
		appearanceReport = nil
		return errors.New("the application appearance observer is refused (sp_appearance_observe, see the native error record)")
	}
	return nil
}
