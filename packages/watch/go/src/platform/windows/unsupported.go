//go:build windows

package windows

import (
	"errors"

	"github.com/soksak-app/core/packages/watch/go/src/platform"
)

type implementation struct{}

func init() { platform.Register(implementation{}) }

// RaiseDescriptorLimit is not implemented: no backend of the file watch library is implemented on Windows.
func (implementation) RaiseDescriptorLimit() error {
	return errors.New("file watch is not implemented on windows")
}
