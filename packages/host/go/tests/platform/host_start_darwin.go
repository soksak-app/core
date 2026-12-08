//go:build darwin

package platform

// ActivitySources are the sources of the activity observers that the native library of macOS registers at the start of a host and
// that a test judges (packages/native/src/platform/darwin/activity_observers.m): the notifications of the windows and of their
// occlusion.
var ActivitySources = []string{"activity.window", "activity.occlusion"}

// RunHostStart runs run and answers its code. The native library of macOS registers the activity observers on the calling thread
// (activity_observers.m), so the start of the tests waits for no step of the main run loop.
func RunHostStart(run func() int) (int, error) { return run(), nil }

// OnHostStartThread runs task on the thread that starts a host and waits for it: the calling thread, because the start of a host on
// this system requires the main-thread functions of its framework and not a thread.
func OnHostStartThread(task func()) { task() }
