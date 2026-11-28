package workbench_test

import "github.com/soksak-app/core/packages/host/go/src"

// The application takes the platform appearance operations as values. NewApp reads nothing, and the start of the application reads the
// appearance, so construction in these tests does not call the platform before the application runs.
var (
	systemAppearance = host.SystemAppearanceDark
	systemWatch      = host.WatchSystemAppearance
)
