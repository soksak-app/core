//go:build windows

package windows

import (
	"testing"
	"time"

	sys "golang.org/x/sys/windows"
	"golang.org/x/sys/windows/registry"
)

// testNotificationApplication is the application identifier of the toasts of the tests, which no application uses.
const testNotificationApplication = "app.soksak.test.notifications.go"

// contract: platform.windows.notifications.toast-content
func TestTheToastHoldsTheTitleAndTheBodyAsEscapedText(t *testing.T) {
	got := toastXML(`a <b> & "c"`, "it's")
	want := `<toast><visual><binding template="ToastGeneric"><text>a &lt;b&gt; &amp; &quot;c&quot;</text><text>it&apos;s</text></binding></visual></toast>`
	if got != want {
		t.Fatalf("content %s, want %s", got, want)
	}
}

// contract: platform.windows.notifications.authorization-of-the-setting
func TestOnlyTheEnabledSettingAuthorizesTheToasts(t *testing.T) {
	if got := notificationAuthorization(notificationSettingEnabled); got != "authorized" {
		t.Fatalf("enabled: %q", got)
	}
	// DisabledForApplication, DisabledForUser, DisabledByGroupPolicy and DisabledByManifest.
	for setting := int32(1); setting <= 4; setting++ {
		if got := notificationAuthorization(setting); got != "denied" {
			t.Fatalf("setting %d: %q", setting, got)
		}
	}
	failure := "post: x"
	if got, want := notificationStateEvent("denied", &failure), `{"authorization":"denied","error":"post: x","type":"state"}`; got != want {
		t.Fatalf("state %s, want %s", got, want)
	}
	if got, want := notificationIdentifiedEvent("activated", `["main","s1"]`), `{"identifier":"[\"main\",\"s1\"]","type":"activated"}`; got != want {
		t.Fatalf("activation %s, want %s", got, want)
	}
}

// nextNotificationEvent is the next event of the receiver, which the system delivers within a few seconds.
func nextNotificationEvent(t *testing.T, events chan string) string {
	t.Helper()
	select {
	case event := <-events:
		return event
	case <-time.After(10 * time.Second):
		t.Fatal("no event of the notifications")
		return ""
	}
}

// contract: platform.windows.notifications.toasts-of-the-application
func TestAPostedToastIsInTheCenterUntilTheHostRemovesIt(t *testing.T) {
	t.Cleanup(func() {
		stopNotifications()
		if err := registry.DeleteKey(registry.CURRENT_USER, applicationRegistrationKey(testNotificationApplication)); err != nil {
			t.Errorf("remove the registration of the test application: %v", err)
		}
	})
	if err := registerApplication(testNotificationApplication); err != nil {
		t.Fatal(err)
	}
	events := make(chan string, 8)
	if err := startNotificationsWith(testNotificationApplication, func(event string) { events <- event }, false); err != nil {
		t.Fatal(err)
	}
	if err := startNotificationsWith(testNotificationApplication, func(string) {}, false); err == nil ||
		err.Error() != "system notifications are already started" {
		t.Fatalf("second start: %v", err)
	}
	// Windows keeps the setting of an application from its first toast on, so the first run of the test reads no decision and a
	// later run reads the setting that the first toast made.
	first := nextNotificationEvent(t, events)
	if first != notificationStateEvent("notDetermined", nil) && first != notificationStateEvent("authorized", nil) {
		t.Fatalf("first state %s", first)
	}
	system := implementation{}
	identifier := `["main","s1"]`
	if err := system.PostNotification(identifier, "Build", "done"); err != nil {
		t.Fatal(err)
	}
	if got := nextNotificationEvent(t, events); got != notificationIdentifiedEvent("posted", identifier) {
		t.Fatalf("event %s", got)
	}
	if first == notificationStateEvent("notDetermined", nil) {
		if got := nextNotificationEvent(t, events); got != notificationStateEvent("authorized", nil) {
			t.Fatalf("state after the first toast %s", got)
		}
	}
	expectDelivered(t, `[{"body":"done","identifier":"[\"main\",\"s1\"]","title":"Build"}]`)
	if err := system.PostNotification(identifier, "Build", "failed"); err != nil {
		t.Fatal(err)
	}
	if got := nextNotificationEvent(t, events); got != notificationIdentifiedEvent("posted", identifier) {
		t.Fatalf("event %s", got)
	}
	expectDelivered(t, `[{"body":"failed","identifier":"[\"main\",\"s1\"]","title":"Build"}]`)
	// The system calls the activation handler of the toast when the person presses it.
	toastActivated(identifier)
	if got := nextNotificationEvent(t, events); got != notificationIdentifiedEvent("activated", identifier) {
		t.Fatalf("event %s", got)
	}
	if err := system.RemoveNotification(identifier); err != nil {
		t.Fatal(err)
	}
	expectDelivered(t, `[]`)
	toastActivated(identifier)
	if len(events) != 0 {
		t.Fatalf("the activation of a removed toast delivered %s", <-events)
	}
	if err := system.RemoveNotification(identifier); err != nil {
		t.Fatalf("a second removal: %v", err)
	}
}

// contract: platform.windows.notifications.toasts-of-the-application
func TestTheEventDelegateAnswersItsInterfacesAndRunsItsHandler(t *testing.T) {
	var got [2]uintptr
	delegate := newDelegate(iidToastActivatedHandler, func(sender, args uintptr) { got = [2]uintptr{sender, args} })
	defer comCall(delegate, slotRelease)
	for _, iid := range []sys.GUID{iidUnknown, iidAgileObject, iidToastActivatedHandler} {
		asked, err := queryInterface(delegate, &iid, "delegate")
		if err != nil || asked != delegate {
			t.Fatalf("interface %v: %#x, %v", iid, asked, err)
		}
		comCall(asked, slotRelease)
	}
	if _, err := queryInterface(delegate, &iidToastFailedHandler, "delegate"); err == nil ||
		err.Error() != "delegate: HRESULT 0x80004002" {
		t.Fatalf("another interface: %v", err)
	}
	if result := comCall(delegate, 3, 7, 9); result != 0 || got != [2]uintptr{7, 9} {
		t.Fatalf("invoke: result %#x, arguments %v", result, got)
	}
}

// expectDelivered checks the list of the notifications that the center shows.
func expectDelivered(t *testing.T, want string) {
	t.Helper()
	got, err := deliveredNotificationList()
	if err != nil || got != want {
		t.Fatalf("delivered %s, error %v, want %s", got, err, want)
	}
}
