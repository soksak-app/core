//go:build darwin && diagnostics

package darwin

import (
	"strings"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	common "github.com/soksak-app/core/packages/host/go/src/platform/darwin"
	"github.com/soksak-app/core/packages/host/go/src/platform/darwin/abi"
	// The macOS layer installs the diagnostic native provider of the adapter in the init of its package.
	_ "github.com/soksak-app/core/packages/host/mygo/src/platform/darwin"
)

// In a diagnostic build the macOS layer installs the diagnostic native provider of the adapter before the start of the host, so the
// start of the native library binds the diagnostic functions and the diagnostic callback table, and a later provider is refused.
// contract: mygo.darwin.layer-installs-the-diagnostic-native-provider
func TestTheMacOSLayerInstallsTheDiagnosticNativeProviderOfTheAdapter(t *testing.T) {
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	if err := system.RequireMainThread(); err != nil {
		t.Fatalf("the start of the diagnostic host failed with %v, want the diagnostic functions of the provider", err)
	}
	err = common.InstallDiagnosticNativeProvider(func(abi.DiagnosticCallbacks) (abi.DiagnosticFunctions, error) {
		return abi.DiagnosticFunctions{}, nil
	})
	if err == nil || !strings.Contains(err.Error(), "already installed or startup has begun") {
		t.Fatalf("a second diagnostic provider answered %v, want the refusal of a second provider", err)
	}
}
