//go:build darwin

package system_test

// Checks that the steps that the mygo framework adapter records on macOS name the function of the host that called the adapter.

import (
	"reflect"
	"runtime"
	"slices"
	"sync"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
	adapter "github.com/soksak-app/core/packages/host/mygo/src"
	"github.com/soksak-app/core/packages/host/mygo/tests/support"
)

// stepOfTheHost runs a task through the adapter, as a part of the host does.
func stepOfTheHost(framework *adapter.Framework) { framework.Step(func() {}) }

// postOfTheHost posts a task through the adapter, as a part of the host does.
func postOfTheHost(framework *adapter.Framework, done chan struct{}) {
	framework.Post(func() { close(done) })
}

// functionName is the name that a stack frame gives the function fn.
func functionName(fn any) string { return runtime.FuncForPC(reflect.ValueOf(fn).Pointer()).Name() }

// The step of a task that the host runs or posts through the adapter is named after the function of the host that called the adapter,
// not after the adapter, so a recorded step names its source. Only macOS records the steps of the
// main thread of mygo (row P10 of the host tree).
// contract: mygo.framework.steps-are-named-after-their-caller
func TestAStepAndAPostOfTheAdapterAreNamedAfterTheirCaller(t *testing.T) {
	framework := adapter.NewFramework(&support.SceneWorkbench{})
	var mu sync.Mutex
	senders := []string{}
	flush, stop, err := framework.RecordSteps(func(step host.StepRecord) {
		if step.Kind == "closure" {
			mu.Lock()
			senders = append(senders, step.Callback)
			mu.Unlock()
		}
	}, func(lost uint64) { t.Errorf("the recording lost %d steps", lost) })
	if err != nil {
		t.Fatal(err)
	}
	if flush == nil {
		t.Fatal("the framework returned no recording of the steps on macOS")
	}
	defer stop()
	stepOfTheHost(framework)
	done := make(chan struct{})
	postOfTheHost(framework, done)
	<-done
	// The main thread records a closure after it returned and runs the closures in order, so both records exist once a later one ran.
	framework.Step(func() {})
	flush()
	mu.Lock()
	defer mu.Unlock()
	for _, want := range []string{functionName(stepOfTheHost), functionName(postOfTheHost)} {
		if !slices.Contains(senders, want) {
			t.Errorf("no closure step names %s: %q", want, senders)
		}
	}
}
