//go:build windows

package windows

import (
	"sync"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// The one entrance of the observers of the platform code (docs/spec/logging.md#entrances). Windows has no native library, so this
// entrance stores the registration records of the native entrance of the other systems in the host event log, with their names
// and fields: `native.observe.registered` for each registration and `native.observe.failed` for one that the system refused.

// observeRegistrations counts the registrations of each source by its name.
var observeRegistrations = struct {
	sync.Mutex
	count map[string]uint64
}{count: map[string]uint64{}}

// recordRegistration stores the registration of an observer of source: kind is the mechanism of the system, target what it
// observes, and mode how its deliveries are recorded (`stored`: the receiver stores an event of its own for each delivery).
func recordRegistration(source, kind, target, mode string) {
	observeRegistrations.Lock()
	observeRegistrations.count[source]++
	registrations := observeRegistrations.count[source]
	observeRegistrations.Unlock()
	platform.RecordNative("info", "native.observe.registered", map[string]any{
		"source": source, "kind": kind, "target": target, "mode": mode, "registrations": registrations,
	})
}

// recordObserveFailure stores a registration of source that the system refused, with the reason.
func recordObserveFailure(source, kind string, reason error) {
	platform.RecordNative("error", "native.observe.failed", map[string]any{"source": source, "kind": kind, "reason": reason.Error()})
}
