//go:build linux

package linux

// The application appearance owner of the process (docs/spec/hosts.md#application-appearance), the appearance observer of the
// native library (host_api_appearance.h). Each change of the dark flag arrives through the host callback appearance_changed.

import "errors"

var (
	mainSpApplicationAppearanceIsDark func(dark *bool) bool
	mainSpAppearanceObserve           func() bool
)

func init() {
	bind("main_sp_application_appearance_is_dark", &mainSpApplicationAppearanceIsDark)
	bind("main_sp_appearance_observe", &mainSpAppearanceObserve)
}

// appearanceReport is the function that receives each change of the dark flag. There is one observer per process, so only one
// is kept.
var appearanceReport func(dark bool)

// appearanceChanged is the callback appearance_changed.
func appearanceChanged(dark bool) {
	if appearanceReport == nil {
		panic("native callback appearance_changed arrived before the start of the appearance observer")
	}
	appearanceReport(dark)
}

// ApplicationAppearanceDark returns whether the effective appearance of the application is dark.
func (implementation) ApplicationAppearanceDark() (bool, error) {
	var dark bool
	if !mainSpApplicationAppearanceIsDark(&dark) {
		return false, errors.New("the application appearance is not known (sp_application_appearance_is_dark, see the native error record)")
	}
	return dark, nil
}

// WatchAppearance starts the observer; changed runs on the main thread with the dark flag of each change. The observer does not
// report the flag at its start.
func (implementation) WatchAppearance(changed func(dark bool)) error {
	if appearanceReport != nil {
		return errors.New("the application appearance is already watched")
	}
	appearanceReport = changed
	if !mainSpAppearanceObserve() {
		appearanceReport = nil
		return errors.New("the application appearance observer is refused (sp_appearance_observe, see the native error record)")
	}
	return nil
}
