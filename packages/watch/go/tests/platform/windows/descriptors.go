//go:build windows

package windows

import (
	"errors"

	"github.com/soksak-app/core/packages/watch/go/tests/platform"
)

func init() { platform.Register(descriptors{}) }

type descriptors struct{}

var errNotImplemented = errors.New("file watch cases: not implemented on windows")

func (descriptors) Count() (int, error) { return 0, errNotImplemented }

func (descriptors) Limit(uint64) (func() error, error) { return nil, errNotImplemented }
