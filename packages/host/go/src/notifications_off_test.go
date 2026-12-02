//go:build diagnostics

package host

import "testing"

// --system-notifications off of a diagnostic build starts no notification center and reports the authorization off, so a window
// check asks the person for no permission (docs/spec/hosts.md#application-arguments).
// contract: host.arguments.system-notifications-off
func TestSystemNotificationsOffReportsOffWithoutTheNotificationCenter(t *testing.T) {
	options, err := ParseArguments([]string{"--system-notifications", "on"})
	if err != nil {
		t.Fatalf("parse: %v", err)
	}
	if err := ApplyArguments(options); err == nil || err.Error() != "--system-notifications must be off" {
		t.Fatalf("--system-notifications on: %v, want --system-notifications must be off", err)
	}
	options, err = ParseArguments([]string{"--system-notifications=off"})
	if err != nil {
		t.Fatalf("parse: %v", err)
	}
	t.Cleanup(func() { systemNotificationsOff = false })
	if err := ApplyArguments(options); err != nil {
		t.Fatalf("--system-notifications off: %v", err)
	}
	h := &Host{}
	if err := h.startNotifications(); err != nil {
		t.Fatalf("start: %v", err)
	}
	if h.notifications.Authorization != "off" || h.notifications.Error != nil {
		t.Fatalf("state %+v, want the authorization off without an error", h.notifications)
	}
}
