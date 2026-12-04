//go:build linux && diagnostics

package linux

// The diagnostic capture operations of the Linux module call the functions of host_api_capture.h and answer through the
// diagnostic callbacks of the library; the tests replace the bound functions with functions that answer as the library answers.

import (
	"testing"
)

// diagnosticArrival returns the function of the diagnostic callback table entry name, through which the library delivers that
// callback.
func diagnosticArrival(t *testing.T, name string) any {
	t.Helper()
	for _, entry := range diagnosticCallbacks {
		if entry.name == name {
			return entry.function
		}
	}
	t.Fatalf("the diagnostic callback table has no entry %s", name)
	return nil
}

func TestEachListOfTheDeliveredNotificationsReachesItsCallerInTheOrderOfTheCalls(t *testing.T) {
	saved := listDeliveredNotifications
	t.Cleanup(func() { listDeliveredNotifications = saved })
	calls := 0
	listDeliveredNotifications = func() { calls++ }
	var answers []string
	(implementation{}).DeliveredNotifications(func(json string) { answers = append(answers, "first "+json) })
	(implementation{}).DeliveredNotifications(func(json string) { answers = append(answers, "second "+json) })
	if calls != 2 {
		t.Fatalf("the library received %d calls, want 2", calls)
	}
	deliver := diagnosticArrival(t, "delivered_notifications").(func(uintptr, *byte))
	deliver(0, text(`[{"identifier":"tab-1","title":"Build","body":"Done"}]`))
	deliver(0, text(`[]`))
	want := []string{`first [{"identifier":"tab-1","title":"Build","body":"Done"}]`, "second []"}
	if len(answers) != 2 || answers[0] != want[0] || answers[1] != want[1] {
		t.Fatalf("the lists answered %q, want %q", answers, want)
	}
}
