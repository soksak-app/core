//go:build windows

package windows

// The system preferred language and the Dock menu. Windows has no Dock: the menu of the taskbar button of an application is its
// jump list, so the items of the Dock menu are the tasks of the jump list of the application identifier (application_identifier.go).
// Windows starts a program with the arguments of a task, so each task starts the program with the deep link of the declared command
// of its item, which the deep link of the application arguments delivers to the running process
// (docs/spec/hosts.md#application-arguments). The host builds no application menu on Windows yet, so the application menu returns
// "not implemented on windows" (unsupported.go).

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"strings"
	"sync"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/routine"
	sys "golang.org/x/sys/windows"
)

// dockNewWindowLink is the deep link with which the task of the new window item starts the program: the declared command that opens
// a window.
const dockNewWindowLink = "soksak://core/window.new"

var (
	clsidDestinationList            = sys.GUID{Data1: 0x77f10cf0, Data2: 0x3db5, Data3: 0x4966, Data4: [8]byte{0xb5, 0x20, 0xb7, 0xc5, 0x4f, 0xd3, 0x5e, 0xd6}}
	clsidEnumerableObjectCollection = sys.GUID{Data1: 0x2d3468c1, Data2: 0x36a7, Data3: 0x43b6, Data4: [8]byte{0xac, 0x24, 0xd3, 0xf0, 0x2f, 0xd9, 0x60, 0x7a}}
	clsidShellLink                  = sys.GUID{Data1: 0x00021401, Data4: [8]byte{0xc0, 0, 0, 0, 0, 0, 0, 0x46}}
	iidCustomDestinationList        = sys.GUID{Data1: 0x6332debf, Data2: 0x87b5, Data3: 0x4670, Data4: [8]byte{0x90, 0xc0, 0x5e, 0x57, 0xb4, 0x08, 0xa4, 0x9e}}
	iidObjectArray                  = sys.GUID{Data1: 0x92ca9dcd, Data2: 0x5622, Data3: 0x4bba, Data4: [8]byte{0xa8, 0x05, 0x5e, 0x9f, 0x54, 0x1b, 0xd8, 0xc9}}
	iidObjectCollection             = sys.GUID{Data1: 0x5632b1a4, Data2: 0xe38a, Data3: 0x400a, Data4: [8]byte{0x92, 0x8a, 0xd4, 0xcd, 0x63, 0x23, 0x02, 0x95}}
	iidShellLink                    = sys.GUID{Data1: 0x000214f9, Data4: [8]byte{0xc0, 0, 0, 0, 0, 0, 0, 0x46}}
	iidPropertyStore                = sys.GUID{Data1: 0x886d8eeb, Data2: 0x8cf2, Data3: 0x4446, Data4: [8]byte{0x8d, 0x02, 0xcd, 0xba, 0x1d, 0xbd, 0xcf, 0x99}}
	// pkeyTitle is PKEY_Title, the title of a task.
	pkeyTitle = propertyKey{fmtid: sys.GUID{Data1: 0xf29f85e0, Data2: 0x4ff9, Data3: 0x1068, Data4: [8]byte{0xab, 0x91, 0x08, 0x00, 0x2b, 0x27, 0xb3, 0xd9}}, pid: 2}

	procPropVariantClear = ole32.NewProc("PropVariantClear")
)

// The vtable slots of the interfaces of the jump list (shobjidl_core.h, propsys.h).
const (
	destinationListSetAppID     = 3
	destinationListBeginList    = 4
	destinationListAddUserTasks = 7
	destinationListCommitList   = 8
	destinationListDeleteList   = 10
	destinationListAbortList    = 11
	objectCollectionAddObject   = 5
	shellLinkGetPath            = 3
	shellLinkGetArguments       = 10
	shellLinkSetArguments       = 11
	shellLinkSetPath            = 20
	propertyStoreGetValue       = 5
	propertyStoreSetValue       = 6
	propertyStoreCommit         = 7
	vtLPWSTR                    = 31
)

// propertyKey is PROPERTYKEY.
type propertyKey struct {
	fmtid sys.GUID
	pid   uint32
}

// propVariant is a PROPVARIANT that holds a text (VT_LPWSTR).
type propVariant struct {
	vt                          uint16
	reserved1, reserved2, third uint16
	value                       *uint16
	padding                     uintptr
}

// dockItem is an item of the installed menu with the function that it runs.
type dockItem struct {
	title string
	run   func()
}

var (
	dockMu    sync.Mutex
	dockItems []dockItem
)

// createInstance creates the COM object of class with the interface iid, with one reference.
func createInstance(class, iid *sys.GUID, name string) (uintptr, error) {
	var object uintptr
	// default: the function reports its failure in the HRESULT that it returns.
	if result, _, _ := procCoCreateInstance.Call(uintptr(unsafe.Pointer(class)), 0, classContextInProcess, uintptr(unsafe.Pointer(iid)),
		uintptr(unsafe.Pointer(&object))); failedResult(result) {
		return 0, resultError(name, result)
	}
	return object, nil
}

// taskLink returns the IShellLinkW of a task: the program with arguments, titled title, with one reference.
func taskLink(program, arguments, title string) (link uintptr, err error) {
	failure := func(err error) error { return fmt.Errorf("jump list task %q: %w", title, err) }
	link, err = createInstance(&clsidShellLink, &iidShellLink, "ShellLink")
	if err != nil {
		return 0, failure(err)
	}
	defer func() {
		if err != nil {
			comCall(link, slotRelease)
		}
	}()
	for _, text := range []struct {
		slot  int
		name  string
		value string
	}{{shellLinkSetPath, "SetPath", program}, {shellLinkSetArguments, "SetArguments", arguments}} {
		value, err := sys.UTF16PtrFromString(text.value)
		if err != nil {
			return 0, failure(err)
		}
		if result := comCall(link, text.slot, uintptr(unsafe.Pointer(value))); failedResult(result) {
			return 0, failure(resultError(text.name, result))
		}
	}
	store, err := queryInterface(link, &iidPropertyStore, "IPropertyStore")
	if err != nil {
		return 0, failure(err)
	}
	defer comCall(store, slotRelease)
	text, err := sys.UTF16PtrFromString(title)
	if err != nil {
		return 0, failure(err)
	}
	// The store copies the text during the call.
	value := propVariant{vt: vtLPWSTR, value: text}
	if result := comCall(store, propertyStoreSetValue, uintptr(unsafe.Pointer(&pkeyTitle)), uintptr(unsafe.Pointer(&value))); failedResult(result) {
		return 0, failure(resultError("Title", result))
	}
	if result := comCall(store, propertyStoreCommit); failedResult(result) {
		return 0, failure(resultError("Commit", result))
	}
	return link, nil
}

// writeJumpList replaces the tasks of the jump list of application with tasks, each a title and the arguments of the program.
func writeJumpList(application, program string, tasks [][2]string) error {
	failure := func(err error) error { return fmt.Errorf("jump list: %w", err) }
	list, err := createInstance(&clsidDestinationList, &iidCustomDestinationList, "DestinationList")
	if err != nil {
		return failure(err)
	}
	defer comCall(list, slotRelease)
	identifier, err := sys.UTF16PtrFromString(application)
	if err != nil {
		return failure(err)
	}
	if result := comCall(list, destinationListSetAppID, uintptr(unsafe.Pointer(identifier))); failedResult(result) {
		return failure(resultError("SetAppID", result))
	}
	var slots uint32
	var removed uintptr
	if result := comCall(list, destinationListBeginList, uintptr(unsafe.Pointer(&slots)), uintptr(unsafe.Pointer(&iidObjectArray)),
		uintptr(unsafe.Pointer(&removed))); failedResult(result) {
		return failure(resultError("BeginList", result))
	}
	comCall(removed, slotRelease)
	if err := fillJumpList(list, program, tasks); err != nil {
		if result := comCall(list, destinationListAbortList); failedResult(result) {
			return failure(fmt.Errorf("%w; %w", err, resultError("AbortList", result)))
		}
		return failure(err)
	}
	return nil
}

// fillJumpList adds the tasks to the list that BeginList opened and commits it.
func fillJumpList(list uintptr, program string, tasks [][2]string) error {
	collection, err := createInstance(&clsidEnumerableObjectCollection, &iidObjectCollection, "EnumerableObjectCollection")
	if err != nil {
		return err
	}
	defer comCall(collection, slotRelease)
	for _, task := range tasks {
		link, err := taskLink(program, task[1], task[0])
		if err != nil {
			return err
		}
		result := comCall(collection, objectCollectionAddObject, link)
		comCall(link, slotRelease)
		if failedResult(result) {
			return resultError("AddObject", result)
		}
	}
	array, err := queryInterface(collection, &iidObjectArray, "IObjectArray")
	if err != nil {
		return err
	}
	defer comCall(array, slotRelease)
	if result := comCall(list, destinationListAddUserTasks, array); failedResult(result) {
		return resultError("AddUserTasks", result)
	}
	if result := comCall(list, destinationListCommitList); failedResult(result) {
		return resultError("CommitList", result)
	}
	return nil
}

// InstallDock installs the jump list with the new window item of the title newWindowTitle, which runs newWindow. Call it on the UI
// thread. The jump list belongs to the application identifier that the process sets at its start (application_identifier.go), so
// the identifier of the host names nothing more here, and the deep link of a task reaches the running process through the deep link
// of the application arguments, so openLink is not called.
func (implementation) InstallDock(_ string, newWindowTitle string, newWindow func(), _ func(string)) error {
	application, err := currentApplicationIdentifier("the jump list")
	if err != nil {
		return err
	}
	program, err := os.Executable()
	if err != nil {
		return fmt.Errorf("jump list: the program path is unknown: %w", err)
	}
	if err := writeJumpList(application, program, [][2]string{{newWindowTitle, dockNewWindowLink}}); err != nil {
		return err
	}
	dockMu.Lock()
	dockItems = []dockItem{{title: newWindowTitle, run: newWindow}}
	dockMu.Unlock()
	return nil
}

// DockItems returns the titles of the items of the installed menu as a JSON array, in their order.
func (implementation) DockItems() (string, error) {
	dockMu.Lock()
	titles := make([]string, 0, len(dockItems))
	for _, item := range dockItems {
		titles = append(titles, item.title)
	}
	dockMu.Unlock()
	text, err := json.Marshal(titles)
	if err != nil {
		return "", fmt.Errorf("Dock menu: %w", err)
	}
	return string(text), nil
}

// DockSelect runs the item with the title title, as a task of the jump list runs it in the running process. The item runs on a
// goroutine of its own, as the Dock menu of macOS runs it, because its function waits for steps of the UI thread.
func (implementation) DockSelect(title string) error {
	dockMu.Lock()
	defer dockMu.Unlock()
	for _, item := range dockItems {
		if item.title == title {
			routine.Go("dock-new-window", item.run)
			return nil
		}
	}
	return fmt.Errorf("Dock menu has no item %q", title)
}

// PreferredLanguage returns the main tag of the first preferred UI language of the user (GetUserPreferredUILanguages), for
// example "ko" of "ko-KR". The caller decides whether that tag is a language of the contract table.
func (implementation) PreferredLanguage() (string, error) {
	languages, err := sys.GetUserPreferredUILanguages(sys.MUI_LANGUAGE_NAME)
	if err != nil {
		return "", fmt.Errorf("preferred language: GetUserPreferredUILanguages: %w", err)
	}
	return mainLanguageTag(languages)
}

// mainLanguageTag returns the primary subtag of the first language name in lower case: the part before the first hyphen of
// a BCP 47 name, as the Linux host takes the part before the territory.
func mainLanguageTag(languages []string) (string, error) {
	if len(languages) == 0 || languages[0] == "" {
		return "", errors.New("preferred language: GetUserPreferredUILanguages names no language")
	}
	tag := languages[0]
	if hyphen := strings.IndexByte(tag, '-'); hyphen >= 0 {
		tag = tag[:hyphen]
	}
	return strings.ToLower(tag), nil
}
