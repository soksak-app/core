//go:build darwin && diagnostics

package darwin

// The installation of the diagnostic native provider of the Go module, which the startup of the test process installed.

import "testing"

// The diagnostic provider is installed once before the host starts: a missing provider and a second installation are refused.
// contract: platform.native-provider.diagnostic-provider-installs-once
func TestTheDiagnosticProviderInstallsOnce(t *testing.T) {
	if err := InstallDiagnosticNativeProvider(nil); err == nil || err.Error() != "diagnostic native provider is nil" {
		t.Errorf("a missing provider answered %v", err)
	}
	err := InstallDiagnosticNativeProvider(diagnosticProvider)
	if err == nil || err.Error() != "diagnostic native provider is already installed or startup has begun" {
		t.Errorf("a second installation answered %v", err)
	}
}
