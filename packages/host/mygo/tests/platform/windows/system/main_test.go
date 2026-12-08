//go:build windows

package system

import (
	"testing"

	"github.com/soksak-app/core/packages/host/mygo/tests/support"
)

// TestMain runs the application of the framework on the main thread and the tests in it.
func TestMain(m *testing.M) { support.Main(m, nil, func() {}) }
