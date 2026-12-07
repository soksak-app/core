//go:build darwin

package darwin

import (
	"strings"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	common "github.com/soksak-app/core/packages/host/go/src/platform/darwin"
	"github.com/soksak-app/core/packages/host/go/src/platform/darwin/abi"
	// The macOS layer installs the native provider of the adapter in the init of its package.
	_ "github.com/soksak-app/core/packages/host/mygo/src/platform/darwin"
)

// The macOS layer installs the native provider of the adapter before the start of the host, so the start of the native library
// finds the worker functions of the mygo fork and the callback table of the adapter, and a later provider is refused.
// contract: mygo.darwin.layer-installs-the-native-provider
func TestTheMacOSLayerInstallsTheNativeProviderOfTheAdapter(t *testing.T) {
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	if err := system.RequireMainThread(); err != nil {
		t.Fatalf("the start of the host failed with %v, want the main-thread functions of the provider", err)
	}
	err = common.InstallNativeProvider(func(abi.Callbacks) (abi.NativeFunctions, error) { return abi.NativeFunctions{}, nil })
	if err == nil || !strings.Contains(err.Error(), "already installed or startup has begun") {
		t.Fatalf("a second provider answered %v, want the refusal of a second provider", err)
	}
}
