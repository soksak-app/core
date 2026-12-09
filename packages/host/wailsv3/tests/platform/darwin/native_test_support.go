//go:build darwin

package darwin

import "github.com/soksak-app/core/packages/host/go/tests/platform/darwin/standalone"

// InstallTestSupport connects native test observers to the production library that the Wails adapter loads with purego: the
// standalone support opens the same library (SOKSAK_NATIVE_LIBRARY), so both share one handle and its state.
func InstallTestSupport() error { return standalone.InstallTestSupport() }
