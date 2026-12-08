//go:build linux

package linux

import (
	"testing"

	"github.com/soksak-app/core/packages/host/go/tests/support/platform"
)

type system struct{}

func init() { platform.Register(system{}) }

// IsolateUserEnvironment does nothing: Linux keeps the PATH of the user in the startup files of the login shell, which a check
// writes in a home of its own.
func (system) IsolateUserEnvironment(testing.TB) {}

// UserPath is "": Linux holds no user variable Path apart from the login shell.
func (system) UserPath(testing.TB) string { return "" }
