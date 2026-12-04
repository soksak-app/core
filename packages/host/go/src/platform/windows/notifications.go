//go:build windows

package windows

// The system notifications of Windows: each notification of the host is a toast of the application identifier of the process
// (application_identifier.go), which the notification center keeps after its popup until the person or the host removes it.
// Windows names a toast by a tag of at most 64 characters within a group, and an identifier of the host is longer, so the module
// gives each identifier a tag of its own and keeps the identifier, the title and the body of each posted toast. A toast with the
// tag of a posted toast replaces it. The activation of a toast and the failure of its show arrive on a thread of the system and are
// delivered to the receiver on the UI thread, as the events of the other systems are.
//
// The toasts are Windows Runtime classes. No maintained Go library calls them: golang.org/x/sys/windows and go-ole give COM and
// IInspectable but no projection of Windows.UI.Notifications, and the Go toast libraries start PowerShell, so a failure of the show
// and the activation of a toast do not return to the process. The module therefore activates the classes through
// RoGetActivationFactory and calls the slots of their interfaces, whose order and identifiers come from the Windows metadata
// (Windows.UI.Notifications.winmd), and it implements the two event delegates as COM objects.

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"strings"
	"sync"
	"syscall"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

// notificationGroup is the group of the toasts of the host.
const notificationGroup = "soksak"

var (
	combase                       = sys.NewLazySystemDLL("combase.dll")
	procRoGetActivationFactory    = combase.NewProc("RoGetActivationFactory")
	procCoIncrementMTAUsage       = combase.NewProc("CoIncrementMTAUsage")
	procWindowsCreateString       = combase.NewProc("WindowsCreateString")
	procWindowsDeleteString       = combase.NewProc("WindowsDeleteString")
	procWindowsGetStringRawBuffer = combase.NewProc("WindowsGetStringRawBuffer")
)

// The results and the interfaces of the Windows Runtime that the module uses.
const (
	coENotInitialized = 0x800401F0
	eNoInterface      = 0x80004002
	errorNotFound     = 0x80070490
)

var (
	iidAgileObject                = sys.GUID{Data1: 0x94ea2b94, Data2: 0xe9cc, Data3: 0x49e0, Data4: [8]byte{0xc0, 0xff, 0xee, 0x64, 0xca, 0x8f, 0x5b, 0x90}}
	iidActivationFactory          = sys.GUID{Data1: 0x00000035, Data2: 0x0000, Data3: 0x0000, Data4: [8]byte{0xc0, 0, 0, 0, 0, 0, 0, 0x46}}
	iidXmlDocument                = sys.GUID{Data1: 0xf7f3a506, Data2: 0x1e87, Data3: 0x42d6, Data4: [8]byte{0xbc, 0xfb, 0xb8, 0xc8, 0x09, 0xfa, 0x54, 0x94}}
	iidXmlDocumentIO              = sys.GUID{Data1: 0x6cd0e74e, Data2: 0xee65, Data3: 0x4489, Data4: [8]byte{0x9e, 0xbf, 0xca, 0x43, 0xe8, 0x7b, 0xa6, 0x37}}
	iidToastManagerStatics        = sys.GUID{Data1: 0x50ac103f, Data2: 0xd235, Data3: 0x4598, Data4: [8]byte{0xbb, 0xef, 0x98, 0xfe, 0x4d, 0x1a, 0x3a, 0xd4}}
	iidToastManagerStatics2       = sys.GUID{Data1: 0x7ab93c52, Data2: 0x0e48, Data3: 0x4750, Data4: [8]byte{0xba, 0x9d, 0x1a, 0x41, 0x13, 0x98, 0x18, 0x47}}
	iidToastHistory2              = sys.GUID{Data1: 0x3bc3d253, Data2: 0x2f31, Data3: 0x4092, Data4: [8]byte{0x91, 0x29, 0x8a, 0xd5, 0xab, 0xf0, 0x67, 0xda}}
	iidToastFactory               = sys.GUID{Data1: 0x04124b20, Data2: 0x82c6, Data3: 0x4229, Data4: [8]byte{0xb1, 0x09, 0xfd, 0x9e, 0xd4, 0x66, 0x2b, 0x53}}
	iidToastNotification2         = sys.GUID{Data1: 0x9dfb9fd1, Data2: 0x143a, Data3: 0x490e, Data4: [8]byte{0x90, 0xbf, 0xb9, 0xfb, 0xa7, 0x13, 0x2d, 0xe7}}
	iidToastFailedEventArgs       = sys.GUID{Data1: 0x35176862, Data2: 0xcfd4, Data3: 0x44f8, Data4: [8]byte{0xad, 0x64, 0xf5, 0x00, 0xfd, 0x89, 0x6c, 0x3b}}
	iidToastActivatedHandler      = sys.GUID{Data1: 0xab54de2d, Data2: 0x97d9, Data3: 0x5528, Data4: [8]byte{0xb6, 0xad, 0x10, 0x5a, 0xfe, 0x15, 0x65, 0x30}}
	iidToastFailedHandler         = sys.GUID{Data1: 0x95e3e803, Data2: 0xc969, Data3: 0x5e3a, Data4: [8]byte{0x97, 0x53, 0xea, 0x2a, 0xd2, 0x2a, 0x9a, 0x33}}
	classXmlDocument              = "Windows.Data.Xml.Dom.XmlDocument"
	classToastNotification        = "Windows.UI.Notifications.ToastNotification"
	classToastNotificationManager = "Windows.UI.Notifications.ToastNotificationManager"
)

// The vtable slots of the interfaces, after the six slots of IInspectable.
const (
	activationFactoryActivateInstance  = 6
	xmlDocumentIOLoadXml               = 6
	toastManagerCreateNotifierWithID   = 7
	toastManagerStatics2History        = 6
	toastHistoryRemoveGroupedTagWithID = 8
	toastHistory2GetHistoryWithID      = 7
	toastFactoryCreate                 = 6
	toastAddActivated                  = 11
	toastAddFailed                     = 13
	toast2SetTag                       = 6
	toast2Tag                          = 7
	toast2SetGroup                     = 8
	toast2Group                        = 9
	toast2SetSuppressPopup             = 10
	toastNotifierShow                  = 6
	toastNotifierSetting               = 8
	toastFailedArgsErrorCode           = 6
	vectorViewGetAt                    = 6
	vectorViewSize                     = 7
)

// notificationSettingEnabled is NotificationSetting.Enabled; the other values name who turned the toasts off.
const notificationSettingEnabled = 0

// newHString makes a Windows Runtime string of text, which the caller deletes.
func newHString(text string) (uintptr, error) {
	units, err := sys.UTF16FromString(text)
	if err != nil {
		return 0, fmt.Errorf("text %q: %w", text, err)
	}
	var value uintptr
	// default: the function reports its failure in the HRESULT that it returns.
	if result, _, _ := procWindowsCreateString.Call(uintptr(unsafe.Pointer(&units[0])), uintptr(len(units)-1),
		uintptr(unsafe.Pointer(&value))); failedResult(result) {
		return 0, resultError("WindowsCreateString", result)
	}
	return value, nil
}

// deleteHString deletes a Windows Runtime string; the function returns S_OK for every string, a null one included.
func deleteHString(value uintptr) {
	// default: WindowsDeleteString returns S_OK for every string that it receives.
	procWindowsDeleteString.Call(value)
}

// hstringText copies the text of a Windows Runtime string, which is memory of the runtime and not of Go.
func hstringText(value uintptr) string {
	var length uint32
	// default: WindowsGetStringRawBuffer has no failure; it answers an empty text for a null string.
	buffer, _, _ := procWindowsGetStringRawBuffer.Call(value, uintptr(unsafe.Pointer(&length)))
	if length == 0 {
		return ""
	}
	units := make([]uint16, length)
	// default: RtlMoveMemory returns nothing and sets no error.
	procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&units[0])), buffer, uintptr(length)*2)
	return syscall.UTF16ToString(units)
}

// runtimeMTA makes the calls of a thread without COM run in the multithreaded apartment of the process, once.
var runtimeMTA = sync.OnceValue(func() error {
	var cookie uintptr
	// default: the function reports its failure in the HRESULT that it returns.
	if result, _, _ := procCoIncrementMTAUsage.Call(uintptr(unsafe.Pointer(&cookie))); failedResult(result) {
		return resultError("CoIncrementMTAUsage", result)
	}
	return nil
})

// activationFactory returns the factory of class with the interface iid, with one reference. A thread that has not initialized COM
// receives CO_E_NOTINITIALIZED; the call then joins the multithreaded apartment of the process and asks again, as windows-rs does.
func activationFactory(class string, iid *sys.GUID) (uintptr, error) {
	name, err := newHString(class)
	if err != nil {
		return 0, err
	}
	defer deleteHString(name)
	var factory uintptr
	ask := func() uintptr {
		// default: the function reports its failure in the HRESULT that it returns.
		result, _, _ := procRoGetActivationFactory.Call(name, uintptr(unsafe.Pointer(iid)), uintptr(unsafe.Pointer(&factory)))
		return result
	}
	result := ask()
	if uint32(result) == coENotInitialized {
		if err := runtimeMTA(); err != nil {
			return 0, err
		}
		result = ask()
	}
	if failedResult(result) {
		return 0, resultError("RoGetActivationFactory "+class, result)
	}
	return factory, nil
}

// readGUID copies the GUID at address, which is memory of COM and not of Go.
func readGUID(address uintptr) sys.GUID {
	var value sys.GUID
	// default: RtlMoveMemory returns nothing and sets no error.
	procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&value)), address, unsafe.Sizeof(value))
	return value
}

// eventDelegate is a COM object of an event delegate of the Windows Runtime: IUnknown, the delegate interface iid and IAgileObject,
// so the runtime calls it on any thread. delegates keeps it for as long as COM holds it, because COM holds an address that the
// collector does not see.
type eventDelegate struct {
	vtable *[4]uintptr
	refs   int32
	iid    sys.GUID
	invoke func(sender, args uintptr)
}

var (
	delegatesMu sync.Mutex
	delegates   = map[uintptr]*eventDelegate{}

	delegateVtable = sync.OnceValue(func() *[4]uintptr {
		query := syscall.NewCallback(func(this, iid, out uintptr) uintptr {
			delegatesMu.Lock()
			defer delegatesMu.Unlock()
			delegate := delegates[this]
			asked := readGUID(iid)
			if delegate == nil || (asked != iidUnknown && asked != iidAgileObject && asked != delegate.iid) {
				writeAddress(out, 0)
				return eNoInterface
			}
			delegate.refs++
			writeAddress(out, this)
			return 0
		})
		addRef := syscall.NewCallback(func(this uintptr) uintptr {
			delegatesMu.Lock()
			defer delegatesMu.Unlock()
			delegate := delegates[this]
			if delegate == nil {
				return 0
			}
			delegate.refs++
			return uintptr(delegate.refs)
		})
		release := syscall.NewCallback(func(this uintptr) uintptr {
			delegatesMu.Lock()
			defer delegatesMu.Unlock()
			delegate := delegates[this]
			if delegate == nil {
				return 0
			}
			delegate.refs--
			if delegate.refs == 0 {
				delete(delegates, this)
			}
			return uintptr(delegate.refs)
		})
		invoke := syscall.NewCallback(func(this, sender, args uintptr) uintptr {
			delegatesMu.Lock()
			delegate := delegates[this]
			delegatesMu.Unlock()
			if delegate != nil {
				delegate.invoke(sender, args)
			}
			return 0
		})
		return &[4]uintptr{query, addRef, release, invoke}
	})
)

// newDelegate returns the address of an event delegate with the interface iid, which holds one reference for the caller.
func newDelegate(iid sys.GUID, invoke func(sender, args uintptr)) uintptr {
	delegate := &eventDelegate{vtable: delegateVtable(), refs: 1, iid: iid, invoke: invoke}
	address := uintptr(unsafe.Pointer(delegate))
	delegatesMu.Lock()
	delegates[address] = delegate
	delegatesMu.Unlock()
	return address
}

// postedToast is a toast that the host posted and did not remove. toast holds one reference of its IToastNotification, so its
// handlers are delivered while the module holds it.
type postedToast struct {
	tag, title, body string
	toast            uintptr
}

// notificationCenter is the notifications of the process after their start.
type notificationCenter struct {
	application string
	deliver     func(event string)
	// popup tells whether a toast shows its popup; a test posts its toasts to the notification center without one.
	popup         bool
	authorization string
	// failure is the last failure of a show that the system reported after the post, reported with the state.
	failure *string
	posted  map[string]*postedToast
	nextTag uint64
}

var (
	notificationsMu sync.Mutex
	// notifications is the center of the process: one per process, as the notification source of the other systems.
	notifications *notificationCenter
)

// errNotificationsNotStarted is the error of an operation before the start.
var errNotificationsNotStarted = errors.New("system notifications must be started before they are used")

// notificationAuthorization is the authorization of the host contract for the setting of the toasts of the application.
func notificationAuthorization(setting int32) string {
	if setting == notificationSettingEnabled {
		return "authorized"
	}
	return "denied"
}

// notificationStateEvent is the state event with the authorization and the last failure.
func notificationStateEvent(authorization string, failure *string) string {
	return eventJSON(map[string]any{"type": "state", "authorization": authorization, "error": failure})
}

// notificationIdentifiedEvent is the event of an identifier: posted or activated.
func notificationIdentifiedEvent(kind, identifier string) string {
	return eventJSON(map[string]any{"type": kind, "identifier": identifier})
}

// eventJSON writes an event, whose values are texts, as JSON with its keys in order.
func eventJSON(event map[string]any) string {
	text, err := json.Marshal(event)
	if err != nil {
		panic(fmt.Sprintf("notification event %v: %v", event, err)) // the values are texts and nil, which always encode
	}
	return string(text)
}

// xmlEscaper escapes text for the content of an XML element.
var xmlEscaper = strings.NewReplacer("&", "&amp;", "<", "&lt;", ">", "&gt;", `"`, "&quot;", "'", "&apos;")

// toastXML is the content of a toast: the generic template with the title as its first line and the body as its second.
func toastXML(title, body string) string {
	return `<toast><visual><binding template="ToastGeneric"><text>` + xmlEscaper.Replace(title) + `</text><text>` +
		xmlEscaper.Replace(body) + `</text></binding></visual></toast>`
}

// toastNotifier returns the IToastNotifier of application with one reference.
func toastNotifier(application string) (uintptr, error) {
	statics, err := activationFactory(classToastNotificationManager, &iidToastManagerStatics)
	if err != nil {
		return 0, err
	}
	defer comCall(statics, slotRelease)
	name, err := newHString(application)
	if err != nil {
		return 0, err
	}
	defer deleteHString(name)
	var notifier uintptr
	if result := comCall(statics, toastManagerCreateNotifierWithID, name, uintptr(unsafe.Pointer(&notifier))); failedResult(result) {
		return 0, resultError("CreateToastNotifierWithId", result)
	}
	return notifier, nil
}

// currentNotificationAuthorization is the authorization of the application of notifier. Windows keeps a setting for an application
// from its first toast on and answers ERROR_NOT_FOUND before it, so the person has not decided yet and the authorization is
// notDetermined.
func currentNotificationAuthorization(notifier uintptr) (string, error) {
	var setting int32
	result := comCall(notifier, toastNotifierSetting, uintptr(unsafe.Pointer(&setting)))
	switch {
	case uint32(result) == errorNotFound:
		return "notDetermined", nil
	case failedResult(result):
		return "", resultError("the toast setting of the application", result)
	}
	return notificationAuthorization(setting), nil
}

// startNotificationsWith starts the notifications of application with deliver and reports their state through it.
func startNotificationsWith(application string, deliver func(string), popup bool) error {
	notificationsMu.Lock()
	if notifications != nil {
		notificationsMu.Unlock()
		return errors.New("system notifications are already started")
	}
	notifier, err := toastNotifier(application)
	if err != nil {
		notificationsMu.Unlock()
		return err
	}
	authorization, err := currentNotificationAuthorization(notifier)
	comCall(notifier, slotRelease)
	if err != nil {
		notificationsMu.Unlock()
		return err
	}
	notifications = &notificationCenter{application: application, deliver: deliver, popup: popup, authorization: authorization,
		posted: map[string]*postedToast{}}
	notificationsMu.Unlock()
	deliver(notificationStateEvent(authorization, nil))
	return nil
}

// stopNotifications ends the notifications of the process and releases their toasts, so a test starts them again.
func stopNotifications() {
	notificationsMu.Lock()
	defer notificationsMu.Unlock()
	if notifications == nil {
		return
	}
	for _, posted := range notifications.posted {
		comCall(posted.toast, slotRelease)
	}
	notifications = nil
}

// StartNotifications starts to use the system notifications. Call it on the UI thread; the events are delivered to receive on the
// UI thread.
func (implementation) StartNotifications(receive func(event string)) error {
	application, err := currentApplicationIdentifier("system notifications")
	if err != nil {
		return err
	}
	return startNotificationsWith(application, func(event string) {
		if err := post(func() { receive(event) }); err != nil {
			fmt.Fprintf(os.Stderr, "notifications: the event %s is not delivered to the UI thread: %v\n", event, err)
		}
	}, true)
}

// toastShowFailed reports the failure of the show of the toast of identifier, which the system reports after the post.
func toastShowFailed(identifier string, args uintptr) {
	var code int32
	reason := ""
	if args == 0 {
		reason = fmt.Sprintf("post %s: the system reported no failure", identifier)
	} else if result := comCall(args, toastFailedArgsErrorCode, uintptr(unsafe.Pointer(&code))); failedResult(result) {
		reason = fmt.Sprintf("post %s: the failure is unknown: %v", identifier, resultError("ErrorCode", result))
	} else {
		reason = fmt.Sprintf("post %s: %v", identifier, resultError("toast", uintptr(uint32(code))))
	}
	notificationsMu.Lock()
	center := notifications
	if center == nil {
		notificationsMu.Unlock()
		return
	}
	center.failure = &reason
	deliver, event := center.deliver, notificationStateEvent(center.authorization, &reason)
	notificationsMu.Unlock()
	deliver(event)
}

// toastActivated delivers the activation of the toast of identifier while the host has not removed it.
func toastActivated(identifier string) {
	notificationsMu.Lock()
	center := notifications
	if center == nil || center.posted[identifier] == nil {
		notificationsMu.Unlock()
		return
	}
	deliver := center.deliver
	notificationsMu.Unlock()
	deliver(notificationIdentifiedEvent("activated", identifier))
}

// newToast makes the toast of identifier with its content, tag and group and its two handlers, with one reference.
func newToast(identifier, tag, title, body string, popup bool) (toast uintptr, err error) {
	document, err := newXMLDocument(toastXML(title, body))
	if err != nil {
		return 0, fmt.Errorf("post: %w", err)
	}
	defer comCall(document, slotRelease)
	factory, err := activationFactory(classToastNotification, &iidToastFactory)
	if err != nil {
		return 0, fmt.Errorf("post: %w", err)
	}
	defer comCall(factory, slotRelease)
	if result := comCall(factory, toastFactoryCreate, document, uintptr(unsafe.Pointer(&toast))); failedResult(result) {
		return 0, fmt.Errorf("post: %w", resultError("CreateToastNotification", result))
	}
	defer func() {
		if err != nil {
			comCall(toast, slotRelease)
		}
	}()
	second, err := queryInterface(toast, &iidToastNotification2, "IToastNotification2")
	if err != nil {
		return 0, fmt.Errorf("post: %w", err)
	}
	defer comCall(second, slotRelease)
	for _, text := range []struct {
		slot  int
		name  string
		value string
	}{{toast2SetTag, "Tag", tag}, {toast2SetGroup, "Group", notificationGroup}} {
		value, err := newHString(text.value)
		if err != nil {
			return 0, fmt.Errorf("post: %w", err)
		}
		result := comCall(second, text.slot, value)
		deleteHString(value)
		if failedResult(result) {
			return 0, fmt.Errorf("post: %w", resultError(text.name, result))
		}
	}
	if !popup {
		if result := comCall(second, toast2SetSuppressPopup, 1); failedResult(result) {
			return 0, fmt.Errorf("post: %w", resultError("SuppressPopup", result))
		}
	}
	for _, handler := range []struct {
		slot   int
		name   string
		iid    sys.GUID
		invoke func(sender, args uintptr)
	}{
		{toastAddActivated, "Activated", iidToastActivatedHandler, func(uintptr, uintptr) { toastActivated(identifier) }},
		{toastAddFailed, "Failed", iidToastFailedHandler, func(_, args uintptr) { toastShowFailed(identifier, args) }},
	} {
		delegate := newDelegate(handler.iid, handler.invoke)
		var token int64
		result := comCall(toast, handler.slot, delegate, uintptr(unsafe.Pointer(&token)))
		// The toast holds its own reference of the delegate after the registration.
		comCall(delegate, slotRelease)
		if failedResult(result) {
			return 0, fmt.Errorf("post: %w", resultError(handler.name, result))
		}
	}
	return toast, nil
}

// newXMLDocument returns the IXmlDocument of text with one reference.
func newXMLDocument(text string) (uintptr, error) {
	factory, err := activationFactory(classXmlDocument, &iidActivationFactory)
	if err != nil {
		return 0, err
	}
	defer comCall(factory, slotRelease)
	var instance uintptr
	if result := comCall(factory, activationFactoryActivateInstance, uintptr(unsafe.Pointer(&instance))); failedResult(result) {
		return 0, resultError("XmlDocument", result)
	}
	defer comCall(instance, slotRelease)
	io, err := queryInterface(instance, &iidXmlDocumentIO, "IXmlDocumentIO")
	if err != nil {
		return 0, err
	}
	defer comCall(io, slotRelease)
	content, err := newHString(text)
	if err != nil {
		return 0, err
	}
	defer deleteHString(content)
	if result := comCall(io, xmlDocumentIOLoadXml, content); failedResult(result) {
		return 0, resultError("LoadXml", result)
	}
	return queryInterface(instance, &iidXmlDocument, "IXmlDocument")
}

// PostNotification posts or replaces the notification of identifier. Call it on the UI thread.
func (implementation) PostNotification(identifier, title, body string) error {
	// The lock is released before the system calls, so an event that the system delivers during the show takes it.
	notificationsMu.Lock()
	center := notifications
	if center == nil {
		notificationsMu.Unlock()
		return errNotificationsNotStarted
	}
	tag := ""
	if posted := center.posted[identifier]; posted != nil {
		tag = posted.tag
	} else {
		center.nextTag++
		tag = fmt.Sprintf("n%d", center.nextTag)
	}
	application, popup := center.application, center.popup
	notificationsMu.Unlock()
	toast, err := newToast(identifier, tag, title, body, popup)
	if err != nil {
		return err
	}
	notifier, err := toastNotifier(application)
	if err != nil {
		comCall(toast, slotRelease)
		return err
	}
	defer comCall(notifier, slotRelease)
	if result := comCall(notifier, toastNotifierShow, toast); failedResult(result) {
		comCall(toast, slotRelease)
		return fmt.Errorf("post: %w", resultError("Show", result))
	}
	// The first toast of the application makes Windows keep a setting for it, so the authorization is read again.
	authorization, err := currentNotificationAuthorization(notifier)
	if err != nil {
		comCall(toast, slotRelease)
		return err
	}
	notificationsMu.Lock()
	if notifications != center {
		notificationsMu.Unlock()
		comCall(toast, slotRelease)
		return errors.New("system notifications ended during the post")
	}
	if previous := center.posted[identifier]; previous != nil {
		comCall(previous.toast, slotRelease)
	}
	center.posted[identifier] = &postedToast{tag: tag, title: title, body: body, toast: toast}
	changed := ""
	if center.authorization != authorization {
		center.authorization = authorization
		changed = notificationStateEvent(authorization, center.failure)
	}
	deliver := center.deliver
	notificationsMu.Unlock()
	deliver(notificationIdentifiedEvent("posted", identifier))
	if changed != "" {
		deliver(changed)
	}
	return nil
}

// toastHistory returns the IToastNotificationHistory with one reference.
func toastHistory() (uintptr, error) {
	statics, err := activationFactory(classToastNotificationManager, &iidToastManagerStatics2)
	if err != nil {
		return 0, err
	}
	defer comCall(statics, slotRelease)
	var history uintptr
	if result := comCall(statics, toastManagerStatics2History, uintptr(unsafe.Pointer(&history))); failedResult(result) {
		return 0, resultError("History", result)
	}
	return history, nil
}

// RemoveNotification removes the notification of identifier from the notification center. An identifier that is not posted
// changes nothing. Call it on the UI thread.
func (implementation) RemoveNotification(identifier string) error {
	notificationsMu.Lock()
	defer notificationsMu.Unlock()
	center := notifications
	if center == nil {
		return errNotificationsNotStarted
	}
	posted := center.posted[identifier]
	if posted == nil {
		return nil
	}
	history, err := toastHistory()
	if err != nil {
		return fmt.Errorf("remove %s: %w", identifier, err)
	}
	defer comCall(history, slotRelease)
	texts := make([]uintptr, 0, 3)
	defer func() {
		for _, text := range texts {
			deleteHString(text)
		}
	}()
	for _, value := range []string{posted.tag, notificationGroup, center.application} {
		text, err := newHString(value)
		if err != nil {
			return fmt.Errorf("remove %s: %w", identifier, err)
		}
		texts = append(texts, text)
	}
	if result := comCall(history, toastHistoryRemoveGroupedTagWithID, texts[0], texts[1], texts[2]); failedResult(result) {
		return fmt.Errorf("remove %s: %w", identifier, resultError("RemoveGroupedTagWithId", result))
	}
	comCall(posted.toast, slotRelease)
	delete(center.posted, identifier)
	return nil
}

// toastText reads a text property of the IToastNotification2 of a toast.
func toastText(toast uintptr, slot int, name string) (string, error) {
	second, err := queryInterface(toast, &iidToastNotification2, "IToastNotification2")
	if err != nil {
		return "", err
	}
	defer comCall(second, slotRelease)
	var value uintptr
	if result := comCall(second, slot, uintptr(unsafe.Pointer(&value))); failedResult(result) {
		return "", resultError(name, result)
	}
	defer deleteHString(value)
	return hstringText(value), nil
}

// deliveredNotificationList is the notifications that the host posted and that the notification center still shows, as
// [{identifier, title, body}] in the order of the history of the center.
func deliveredNotificationList() (string, error) {
	notificationsMu.Lock()
	defer notificationsMu.Unlock()
	center := notifications
	if center == nil {
		return "", errNotificationsNotStarted
	}
	failure := func(err error) error { return fmt.Errorf("notification history: %w", err) }
	history, err := toastHistory()
	if err != nil {
		return "", failure(err)
	}
	defer comCall(history, slotRelease)
	second, err := queryInterface(history, &iidToastHistory2, "IToastNotificationHistory2")
	if err != nil {
		return "", failure(err)
	}
	defer comCall(second, slotRelease)
	application, err := newHString(center.application)
	if err != nil {
		return "", failure(err)
	}
	defer deleteHString(application)
	var toasts uintptr
	if result := comCall(second, toastHistory2GetHistoryWithID, application, uintptr(unsafe.Pointer(&toasts))); failedResult(result) {
		return "", failure(resultError("GetHistoryWithId", result))
	}
	defer comCall(toasts, slotRelease)
	var size uint32
	if result := comCall(toasts, vectorViewSize, uintptr(unsafe.Pointer(&size))); failedResult(result) {
		return "", failure(resultError("Size", result))
	}
	list := []map[string]string{}
	for index := range size {
		var toast uintptr
		if result := comCall(toasts, vectorViewGetAt, uintptr(index), uintptr(unsafe.Pointer(&toast))); failedResult(result) {
			return "", failure(resultError("GetAt", result))
		}
		group, groupErr := toastText(toast, toast2Group, "Group")
		tag, tagErr := toastText(toast, toast2Tag, "Tag")
		comCall(toast, slotRelease)
		if err := errors.Join(groupErr, tagErr); err != nil {
			return "", failure(err)
		}
		if group != notificationGroup {
			continue
		}
		for identifier, posted := range center.posted {
			if posted.tag == tag {
				list = append(list, map[string]string{"identifier": identifier, "title": posted.title, "body": posted.body})
			}
		}
	}
	text, err := json.Marshal(list)
	if err != nil {
		return "", failure(err)
	}
	return string(text), nil
}
