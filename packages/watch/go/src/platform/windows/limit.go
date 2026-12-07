//go:build windows

package windows

import "github.com/soksak-app/core/packages/watch/go/src/platform"

type implementation struct{}

func init() { platform.Register(implementation{}) }

// RaiseDescriptorLimit raises nothing: Windows bounds the handles of a process by its handle table, which grows with the handles,
// and has no soft limit of open handles that a process raises. fsnotify watches through ReadDirectoryChangesW on Windows.
func (implementation) RaiseDescriptorLimit() error {
	return nil
}
