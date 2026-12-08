//go:build darwin

package darwin

// EndedWatch answers false: fsnotify answers the removal of a watch that the system ended with ErrNonExistentWatch, which the
// watcher reads itself.
func (implementation) EndedWatch(error) bool { return false }
