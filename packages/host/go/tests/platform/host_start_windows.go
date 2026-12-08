package platform

import "errors"

// ActivitySources are the sources of the activity observers that the platform code of Windows registers at the start of a host
// (packages/host/go/src/platform/windows/activity_observers.go): the foreground window, the minimize of the windows of the process,
// the screen and the input source.
var ActivitySources = []string{
	"activity.window_focus",
	"activity.window_state",
	"activity.screen",
	"activity.input_source",
}

// RunHostStart answers that the start of a host is not implemented on Windows.
func RunHostStart(func() int) (int, error) {
	return 0, errors.New("the start of a host is not implemented on windows")
}
