package workbench_test

import (
	"context"
	"encoding/json"
	"testing"
	"time"
)

// A request that a view sends wakes a test that waits for it, when no step is pending: the relay records the request, and the
// wait judges its state again at that change (docs/spec/exposure.md#registration).
func TestAViewRequestWakesTheWaitingTest(t *testing.T) {
	r := newViewRelayWith(t, &surfaceHost{}, installedDocument)
	// A wake that an earlier test left unread would let this wait end without the request.
	select {
	case <-activity.changed:
	default:
	}
	pending := make(steps, 1)
	checked := make(chan struct{}, 1)
	done := func() bool {
		r.mu.Lock()
		defer r.mu.Unlock()
		select {
		case checked <- struct{}{}:
		default:
		}
		return len(r.requests) > 0
	}
	waited := make(chan struct{})
	go func() {
		pending.until(t, done)
		close(waited)
	}()
	<-checked
	if _, err := r.stored.calls["viewRequest"](context.Background(), json.RawMessage(`{"command":"textprobe.drop"}`)); err != nil {
		t.Fatal(err)
	}
	select {
	case <-waited:
	case <-time.After(5 * time.Second):
		t.Fatal("the wait for the view request does not wake: no step is pending and the request sent no wake")
	}
}
