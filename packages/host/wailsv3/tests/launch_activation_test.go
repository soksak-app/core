package adapter_test

// Checks the launch activation of the application (docs/spec/hosts.md#launch-activation).

import (
	"testing"

	"github.com/wailsapp/wails/v3/pkg/application"

	adapter "github.com/soksak-app/core/packages/host/wailsv3/src"
)

// contract: application.launch.system-decides-activation
func TestTheApplicationLeavesTheLaunchActivationToTheSystem(t *testing.T) {
	options := adapter.LaunchMacOptions()
	if options.ActivationPolicy != application.ActivationPolicyRegular {
		t.Fatalf("activation policy %d, want regular", options.ActivationPolicy)
	}
	if !options.DisableActivationOnLaunch {
		t.Fatal("the application activates itself when it finishes launching, so a launch that requested no activation takes the focus")
	}
}

// contract: application.window.opens-without-taking-the-front
func TestAWindowShowsThroughTheShowOfTheHost(t *testing.T) {
	if adapter.LaunchMacOptions().WindowShow == nil {
		t.Fatal("a shown window comes to the front while another application is active")
	}
	if adapter.LaunchWindowsOptions().WindowShow == nil {
		t.Fatal("a shown window comes to the front on Windows while another application is active")
	}
}

// The platform takes the WebView2 of each window from its set up to its close.
// contract: application.window.webview-of-each-window-goes-to-the-platform
func TestTheWebViewOfEachWindowGoesToThePlatform(t *testing.T) {
	options := adapter.LaunchWindowsOptions()
	if options.WebviewReady == nil || options.WebviewClosed == nil {
		t.Fatal("the platform does not take the WebView2 of a window")
	}
}
