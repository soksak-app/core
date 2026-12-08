//go:build unix

package unix

import (
	"testing"

	// The layer of each Unix system registers itself in an init that builds only on that system.
	_ "github.com/soksak-app/core/packages/sok/go/src/platform/darwin"
	_ "github.com/soksak-app/core/packages/sok/go/src/platform/linux"
	"github.com/soksak-app/core/packages/sok/go/tests/support"
)

// contract: cli.setup.user-path-registration
func TestUserPathRegistrationInstallsOnceAndStaysDisabled(t *testing.T) {
	support.CheckUserPathRegistrationInstallsOnceAndStaysDisabled(t)
}

// contract: cli.setup.user-path-registration
func TestUserPathRegistrationPreservesAnotherBundleAndReportsAConflict(t *testing.T) {
	support.CheckUserPathRegistrationPreservesAnotherBundleAndReportsAConflict(t)
}

// contract: cli.setup.user-path-registration
func TestUserPathEditsTheStartupFilesOfTheLoginShell(t *testing.T) {
	support.CheckUserPathEditsTheStartupFilesOfTheLoginShell(t)
}
