//go:build darwin

package darwin

import (
	"errors"
	"strings"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// notificationReceiver is the function that receives the notification center events. There is one notification center per process, so only one is kept.
var notificationReceiver func(string)

func goHost_notification_event(_ uintptr, json *byte) {
	notificationReceiver(native.GoString(json))
}

// ReceiveDeepLinks keeps nothing: macOS delivers the address of a deep link to the running application as an Apple event (application:openURLs:), which the framework adapter receives, so a later start is no new process.
func (implementation) ReceiveDeepLinks(string, string, string, func(string)) (platform.DeepLinkStart, error) {
	return platform.DeepLinksReceived, nil
}

// SetApplicationIdentifier sets nothing: macOS names the application by the bundle identifier of its Info.plist, which the
// process cannot change.
func (implementation) SetApplicationIdentifier(string) error { return nil }

func (implementation) StartNotifications(receive func(event string)) error {
	// The process starts the notifications once, as the Rust host does: the library holds one receiver.
	if notificationReceiver != nil {
		return errors.New("system notifications are already started")
	}
	notificationReceiver = receive
	if failure := native.StartNotifications(); failure != nil {
		return errors.New(native.GoString(failure))
	}
	return nil
}

// notificationText refuses a text with a NUL byte, which a C text would end at, with the name of its field, as the Rust host does.
func notificationText(field, value string) error {
	if strings.IndexByte(value, 0) >= 0 {
		return errors.New("notification " + field + " contains a NUL byte")
	}
	return nil
}

func (implementation) PostNotification(identifier, title, body string) error {
	for _, text := range [][2]string{{"identifier", identifier}, {"title", title}, {"body", body}} {
		if err := notificationText(text[0], text[1]); err != nil {
			return err
		}
	}
	name, heading, text := native.CString(identifier), native.CString(title), native.CString(body)
	defer native.Free(unsafe.Pointer(name))
	defer native.Free(unsafe.Pointer(heading))
	defer native.Free(unsafe.Pointer(text))
	native.MainSpNotificationsPost(name, heading, text)
	return nil
}

func (implementation) RemoveNotification(identifier string) error {
	if err := notificationText("identifier", identifier); err != nil {
		return err
	}
	name := native.CString(identifier)
	defer native.Free(unsafe.Pointer(name))
	native.MainSpNotificationsRemove(name)
	return nil
}
