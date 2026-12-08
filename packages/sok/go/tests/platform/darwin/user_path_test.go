//go:build darwin

package darwin

import (
	"testing"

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
