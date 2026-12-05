package host

import (
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
)

// stepOnMainThread runs task on the main thread, as the step of a framework does: at once when the caller is the main thread, which a
// step inside a step is, and as a step of the main run loop otherwise.
func stepOnMainThread(task func()) {
	if testplatform.IsMainThread() {
		task()
		return
	}
	runOnMainThread(task)
}
