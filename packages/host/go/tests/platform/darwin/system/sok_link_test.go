//go:build darwin

package system_test

// Checks the link to the sok that the start writes into the configuration directory on macOS (CheckTheStartLinksTheSok of tests/support/sidecars.go).

import (
	"testing"

	"github.com/soksak-app/core/packages/host/go/tests/support"
)

// contract: sidecars.environment.start-links-the-sok
func TestTheStartLinksTheSokOfTheBundleInTheConfigurationDirectory(t *testing.T) {
	support.CheckTheStartLinksTheSok(t)
}
