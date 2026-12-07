//go:build darwin

package darwin

// The system notifications of the Go module against the answers of the native library. The library posts through the notification
// center of the application bundle on the main thread, which a test of this package has not, so the test replaces the bound
// functions with ones that record their calls and calls the event function of the library itself.

import "testing"

// The notifications start once and hand each event of the library to the receiver; a post and a removal hand the library their
// texts, and a text with a NUL byte is refused before the library.
// contract: platform.darwin.notifications-start-once-and-refuse-a-nul
func TestTheNotificationsStartOnceAndRefuseANul(t *testing.T) {
	savedStart, savedPost, savedRemove, savedReceiver := native.StartNotifications, native.MainSpNotificationsPost, native.MainSpNotificationsRemove, notificationReceiver
	t.Cleanup(func() {
		native.StartNotifications, native.MainSpNotificationsPost, native.MainSpNotificationsRemove, notificationReceiver = savedStart, savedPost, savedRemove, savedReceiver
	})
	notificationReceiver = nil
	native.StartNotifications = func() *byte { return nil }
	var events []string
	if err := (implementation{}).StartNotifications(func(event string) { events = append(events, event) }); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).StartNotifications(func(string) {}); err == nil || err.Error() != "system notifications are already started" {
		t.Fatalf("a second start answered %v", err)
	}
	event := native.CString(`{"type":"authorization","granted":true}`)
	goHost_notification_event(0, event)
	if len(events) != 1 || events[0] != `{"type":"authorization","granted":true}` {
		t.Fatalf("the receiver received %q", events)
	}
	var calls [][]string
	native.MainSpNotificationsPost = func(identifier, title, body *byte) {
		calls = append(calls, []string{"post", native.GoString(identifier), native.GoString(title), native.GoString(body)})
	}
	native.MainSpNotificationsRemove = func(identifier *byte) { calls = append(calls, []string{"remove", native.GoString(identifier)}) }
	if err := (implementation{}).PostNotification("n1", "Title", "Body"); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).RemoveNotification("n1"); err != nil {
		t.Fatal(err)
	}
	for _, refused := range []struct {
		call func() error
		want string
	}{
		{func() error { return (implementation{}).PostNotification("n\x00", "Title", "Body") }, "notification identifier contains a NUL byte"},
		{func() error { return (implementation{}).PostNotification("n2", "Ti\x00tle", "Body") }, "notification title contains a NUL byte"},
		{func() error { return (implementation{}).PostNotification("n2", "Title", "Bo\x00dy") }, "notification body contains a NUL byte"},
		{func() error { return (implementation{}).RemoveNotification("n\x00") }, "notification identifier contains a NUL byte"},
	} {
		if err := refused.call(); err == nil || err.Error() != refused.want {
			t.Errorf("a text with a NUL byte answered %v, want %q", err, refused.want)
		}
	}
	if len(calls) != 2 || len(calls[0]) != 4 || calls[0][1] != "n1" || calls[0][2] != "Title" || calls[0][3] != "Body" || calls[1][0] != "remove" || calls[1][1] != "n1" {
		t.Fatalf("the library received %q, want the post and the removal of n1 only", calls)
	}
}
