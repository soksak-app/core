//go:build linux

package linux

// The system notifications of the native library (host_api_notifications.h). The events of the notifications arrive through the
// host callback notification_event.

import (
	"errors"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var (
	startNotifications        func() *byte
	mainSpNotificationsPost   func(identifier, title, body string)
	mainSpNotificationsRemove func(identifier string)
)

func init() {
	bind("startNotifications", &startNotifications)
	bind("main_sp_notifications_post", &mainSpNotificationsPost)
	bind("main_sp_notifications_remove", &mainSpNotificationsRemove)
}

// notificationReceiver is the function that receives the events of the notifications. The library holds one notification source
// per process, so only one is kept.
var notificationReceiver func(string)

// notificationEvent is the callback notification_event.
func notificationEvent(_ uintptr, json *byte) {
	if notificationReceiver == nil {
		panic("native callback notification_event arrived before the start of the notifications")
	}
	notificationReceiver(goString(json))
}

// ReceiveDeepLinks keeps nothing: the desktop delivers the address of a deep link to the running process of a D-Bus activatable application through the session bus, so the host keeps no window for later starts.
func (implementation) ReceiveDeepLinks(string, string, string, func(string)) (platform.DeepLinkStart, error) {
	return platform.DeepLinksReceived, nil
}

// SetApplicationIdentifier sets nothing: the desktop names the application by its desktop file and the notification server by the
// name that the native library gives, so the process holds no identifier of its own.
func (implementation) SetApplicationIdentifier(string) error { return nil }

// StartNotifications starts to use the system notifications. The library answers a static text for a failure.
func (implementation) StartNotifications(receive func(event string)) error {
	if notificationReceiver != nil {
		return errors.New("system notifications are already started")
	}
	notificationReceiver = receive
	if failure := startNotifications(); failure != nil {
		return errors.New(goString(failure))
	}
	return nil
}

// PostNotification posts or replaces the notification of identifier.
func (implementation) PostNotification(identifier, title, body string) error {
	for _, field := range [][2]string{{"identifier", identifier}, {"title", title}, {"body", body}} {
		if err := withoutNul("notification "+field[0], field[1]); err != nil {
			return err
		}
	}
	mainSpNotificationsPost(identifier, title, body)
	return nil
}

// RemoveNotification clears the notification of identifier.
func (implementation) RemoveNotification(identifier string) error {
	if err := withoutNul("notification identifier", identifier); err != nil {
		return err
	}
	mainSpNotificationsRemove(identifier)
	return nil
}
