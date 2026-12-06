package platform_test

// Checks the registry of the main thread of the mygo framework adapter (src/platform/platform.go). This package imports no layer, so
// no layer registers itself before the test.

import (
	"testing"

	adapterplatform "github.com/soksak-app/core/packages/host/mygo/src/platform"
)

// refusal runs register and returns the value of its panic.
func refusal(register func()) (recovered any) {
	defer func() { recovered = recover() }()
	register()
	return nil
}

// Without a registration the main thread is the zero MainThread, a registration without the run loop or the worker query and a
// second registration panic, and the registered functions are the ones that the layer gave.
// contract: mygo.platform.main-thread-is-registered-once
func TestTheMainThreadIsRegisteredOnceWithBothFunctions(t *testing.T) {
	if functions := adapterplatform.RegisteredMainThread(); functions != (adapterplatform.MainThread{}) {
		t.Fatalf("without a registration the main thread is %+v, want the zero MainThread", functions)
	}
	for _, incomplete := range []adapterplatform.MainThread{{}, {RunLoop: 1}, {WorkerQuery: 2}} {
		recovered := refusal(func() { adapterplatform.RegisterMainThread(incomplete) })
		if err, ok := recovered.(error); !ok || err.Error() != "platform: the main thread is registered without its run loop or its worker query" {
			t.Fatalf("the registration of %+v recovered %v, want the refusal of an incomplete main thread", incomplete, recovered)
		}
	}
	registered := adapterplatform.MainThread{RunLoop: 1, WorkerQuery: 2}
	adapterplatform.RegisterMainThread(registered)
	if functions := adapterplatform.RegisteredMainThread(); functions != registered {
		t.Fatalf("the registered main thread is %+v, want %+v", functions, registered)
	}
	recovered := refusal(func() { adapterplatform.RegisterMainThread(adapterplatform.MainThread{RunLoop: 3, WorkerQuery: 4}) })
	if err, ok := recovered.(error); !ok || err.Error() != "platform: the main thread is registered twice" {
		t.Fatalf("a second registration recovered %v, want the refusal of a second registration", recovered)
	}
	if functions := adapterplatform.RegisteredMainThread(); functions != registered {
		t.Fatalf("after the refused registration the main thread is %+v, want %+v", functions, registered)
	}
}
