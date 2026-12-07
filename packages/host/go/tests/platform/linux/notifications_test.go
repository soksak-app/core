//go:build linux

package linux

// The system notifications of the Linux module (src/platform/linux/notifications.go) against the session bus of the display
// session.

import (
	"sync"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// notifications is the one start of the notifications of the test process, because the library holds one notification source per
// process: the result of the start and the first event that its receiver received.
var notifications struct {
	once  sync.Once
	err   error
	first string
}

// startedNotifications starts the notifications of the process once and returns the first event of the start.
func startedNotifications(t *testing.T, system platform.Platform) string {
	t.Helper()
	notifications.once.Do(func() {
		events := make(chan string, 8)
		if notifications.err = system.StartNotifications(func(event string) { events <- event }); notifications.err == nil {
			notifications.first = <-events
		}
	})
	if notifications.err != nil {
		t.Fatalf("the start of the notifications answered %v", notifications.err)
	}
	return notifications.first
}

// The start reports the state of the notifications as its first event, a second start is refused, and a text with a NUL byte is
// refused before the library is called.
// contract: platform.linux.notifications-report-their-state-at-the-start
func TestTheStartOfTheNotificationsReportsTheirState(t *testing.T) {
	system := current(t)
	if event, want := startedNotifications(t, system), `{"type":"state","authorization":"authorized","error":null}`; event != want {
		t.Fatalf("the first event is %s, want %s", event, want)
	}
	if err := system.StartNotifications(func(string) {}); err == nil || err.Error() != "system notifications are already started" {
		t.Fatalf("a second start answered %v", err)
	}
	if err := system.PostNotification("note", "a\x00title", "body"); err == nil || err.Error() != "notification title holds a NUL character" {
		t.Fatalf("a title with a NUL byte answered %v", err)
	}
	if err := system.RemoveNotification("a\x00note"); err == nil || err.Error() != "notification identifier holds a NUL character" {
		t.Fatalf("an identifier with a NUL byte answered %v", err)
	}
}
