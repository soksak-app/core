package platform_test

// Checks the selection of the layer of the operating system of the Wails framework adapter (src/platform/platform.go). This package
// imports no layer, so no layer registers itself before the tests.

import (
	"testing"

	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"

	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
)

// registeredLayer is the layer that the test registers; the registry only holds it.
type registeredLayer struct{ name string }

func (registeredLayer) WatchPageProcessEnd(*application.WebviewWindow, func()) {}
func (registeredLayer) PageCommitEvent() events.WindowEventType {
	return events.Common.WindowRuntimeReady
}
func (registeredLayer) WatchScaleChange(*application.WebviewWindow, func())     {}
func (registeredLayer) WatchOcclusion(*application.WebviewWindow, bool, func()) {}

// Without a layer Current fails and the Linux options are the zero options; the registered layer is the current one, and a second
// registration panics.
// contract: wailsv3.platform.one-layer-per-system
func TestTheAdapterHoldsOneLayerOfTheSystem(t *testing.T) {
	if layer, err := adapterplatform.Current(); err == nil {
		t.Fatalf("without a registered layer Current answered %v", layer)
	}
	if options := adapterplatform.LinuxOptions(); options.RunLoop != 0 || options.WorkerQuery != 0 {
		t.Fatalf("without a registration the Linux options are %+v, want the zero options", options)
	}
	adapterplatform.RegisterLinuxOptions(application.LinuxOptions{RunLoop: 1, WorkerQuery: 2})
	if options := adapterplatform.LinuxOptions(); options.RunLoop != 1 || options.WorkerQuery != 2 {
		t.Fatalf("the Linux options are %+v, want the registered run loop 1 and worker query 2", options)
	}
	first := registeredLayer{name: "first"}
	adapterplatform.Register(first)
	layer, err := adapterplatform.Current()
	if err != nil || layer != first {
		t.Fatalf("Current answered %v, %v; want the registered layer", layer, err)
	}
	defer func() {
		if recovered := recover(); recovered != "platform: layer registered twice" {
			t.Fatalf("a second registration recovered %v, want the panic of the second registration", recovered)
		}
		if layer, err := adapterplatform.Current(); err != nil || layer != first {
			t.Fatalf("after the refused registration Current answered %v, %v; want the first layer", layer, err)
		}
	}()
	adapterplatform.Register(registeredLayer{name: "second"})
}
