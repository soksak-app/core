//go:build linux

package linux

import (
	"errors"
	"syscall"
)

// EndedWatch answers whether err is EINVAL of inotify_rm_watch. The watcher removes a watch descriptor that fsnotify holds for
// a path of its own inotify descriptor, and inotify_rm_watch answers EINVAL for a valid inotify descriptor only when the watch
// descriptor is no longer valid: the kernel ended the watch when the watched path was removed, and fsnotify has not yet read that
// end (IN_IGNORED).
func (implementation) EndedWatch(err error) bool { return errors.Is(err, syscall.EINVAL) }
