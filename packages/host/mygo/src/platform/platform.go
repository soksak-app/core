// Package platform holds what the layer of an operating system of the mygo framework adapter declares to the adapter: the layer of
// a system on which the mygo framework does not run declares the reason, the run of the adapter returns it before the host starts,
// and the test application of the adapter refuses to run with it before it runs a test or a helper
// (docs/spec/hosts.md#mygo-on-linux).
package platform

import (
	"errors"
	"sync"
)

var (
	mu      sync.Mutex
	refusal error
)

// RefuseStart declares that the mygo framework does not run on this system, with reason as the error of the refusal. A nil reason
// and a second declaration panic.
func RefuseStart(reason error) {
	mu.Lock()
	defer mu.Unlock()
	if reason == nil {
		panic(errors.New("platform: a refusal of the start has no reason"))
	}
	if refusal != nil {
		panic(errors.New("platform: the start is refused twice"))
	}
	refusal = reason
}

// StartRefusal returns the reason that the layer of this system declared, or nil when the mygo framework runs on this system.
func StartRefusal() error {
	mu.Lock()
	defer mu.Unlock()
	return refusal
}
