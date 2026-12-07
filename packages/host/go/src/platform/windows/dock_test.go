//go:build windows

package windows

import (
	"os"
	"runtime"
	"strings"
	"testing"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

// dockNewWindow is the title of the new window item in the tests, the title that the host takes from its menu table for Korean.
const dockNewWindow = "새 창"

// contract: platform.windows.preferred-language.main-tag
func TestThePreferredLanguageIsTheMainTagOfTheFirstLanguage(t *testing.T) {
	for _, c := range []struct {
		languages []string
		want      string
	}{
		{[]string{"ko-KR", "en-US"}, "ko"},
		{[]string{"EN-us"}, "en"},
		{[]string{"zh-Hant-TW"}, "zh"},
		{[]string{"fil"}, "fil"},
	} {
		tag, err := mainLanguageTag(c.languages)
		if err != nil || tag != c.want {
			t.Fatalf("languages %q: tag %q, error %v, want %q", c.languages, tag, err, c.want)
		}
	}
	if _, err := mainLanguageTag(nil); err == nil || err.Error() != "preferred language: GetUserPreferredUILanguages names no language" {
		t.Fatalf("no language: error %v", err)
	}
}

// contract: platform.windows.preferred-language.main-tag
func TestThePreferredLanguageReadsTheFirstPreferredUILanguageOfTheUser(t *testing.T) {
	languages, err := sys.GetUserPreferredUILanguages(sys.MUI_LANGUAGE_NAME)
	if err != nil {
		t.Fatal(err)
	}
	tag, err := implementation{}.PreferredLanguage()
	if err != nil {
		t.Fatal(err)
	}
	if want := strings.ToLower(strings.SplitN(languages[0], "-", 2)[0]); tag != want {
		t.Fatalf("tag %q of the languages %q, want %q", tag, languages, want)
	}
}

// apartment joins the single-threaded apartment of COM on the locked thread of the test, as the UI thread of the frameworks does.
func apartment(t *testing.T) {
	t.Helper()
	runtime.LockOSThread()
	if err := sys.CoInitializeEx(0, sys.COINIT_APARTMENTTHREADED); err != nil {
		runtime.UnlockOSThread()
		t.Fatalf("COM apartment: %v", err)
	}
	t.Cleanup(func() {
		sys.CoUninitialize()
		runtime.UnlockOSThread()
	})
}

// linkText reads a text of a shell link through slot.
func linkText(t *testing.T, link uintptr, slot int, args ...uintptr) string {
	t.Helper()
	buffer := make([]uint16, 512)
	all := append([]uintptr{uintptr(unsafe.Pointer(&buffer[0])), uintptr(len(buffer))}, args...)
	if result := comCall(link, slot, all...); failedResult(result) {
		t.Fatal(resultError("shell link", result))
	}
	return sys.UTF16ToString(buffer)
}

// contract: platform.windows.dock.jump-list-tasks
func TestATaskStartsTheProgramWithTheDeepLinkOfItsItem(t *testing.T) {
	apartment(t)
	program, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	link, err := taskLink(program, dockNewWindowLink, dockNewWindow)
	if err != nil {
		t.Fatal(err)
	}
	defer comCall(link, slotRelease)
	if got := linkText(t, link, shellLinkGetPath, 0, 0); got != program {
		t.Fatalf("path %q, want %q", got, program)
	}
	if got := linkText(t, link, shellLinkGetArguments); got != "soksak://core/window.new" {
		t.Fatalf("arguments %q", got)
	}
	store, err := queryInterface(link, &iidPropertyStore, "IPropertyStore")
	if err != nil {
		t.Fatal(err)
	}
	defer comCall(store, slotRelease)
	var value propVariant
	if result := comCall(store, propertyStoreGetValue, uintptr(unsafe.Pointer(&pkeyTitle)), uintptr(unsafe.Pointer(&value))); failedResult(result) {
		t.Fatal(resultError("GetValue", result))
	}
	title := sys.UTF16PtrToString(value.value)
	// default: PropVariantClear frees the text that GetValue allocated; its result is the HRESULT of a valid PROPVARIANT.
	procPropVariantClear.Call(uintptr(unsafe.Pointer(&value)))
	if value.vt != 0 || title != "새 창" {
		t.Fatalf("title %q, type after the clear %d", title, value.vt)
	}
}

// contract: platform.windows.dock.jump-list-tasks
func TestTheJumpListOfTheApplicationTakesTheTasks(t *testing.T) {
	apartment(t)
	const application = "app.soksak.test.jumplist.go"
	program, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	written := writeJumpList(application, program, [][2]string{{dockNewWindow, dockNewWindowLink}})
	list, err := createInstance(&clsidDestinationList, &iidCustomDestinationList, "DestinationList")
	if err != nil {
		t.Fatal(err)
	}
	defer comCall(list, slotRelease)
	identifier, _ := sys.UTF16PtrFromString(application)
	if result := comCall(list, destinationListDeleteList, uintptr(unsafe.Pointer(identifier))); failedResult(result) {
		t.Errorf("remove the jump list of the test application: %v", resultError("DeleteList", result))
	}
	if written != nil {
		t.Fatal(written)
	}
}

// contract: platform.windows.dock.items-run-their-command
func TestAnItemRunsItsFunctionAndAnUnknownTitleIsRefused(t *testing.T) {
	ran := make(chan struct{}, 1)
	dockMu.Lock()
	dockItems = []dockItem{{title: dockNewWindow, run: func() { ran <- struct{}{} }}}
	dockMu.Unlock()
	t.Cleanup(func() {
		dockMu.Lock()
		dockItems = nil
		dockMu.Unlock()
	})
	system := implementation{}
	if got, err := system.DockItems(); err != nil || got != `["새 창"]` {
		t.Fatalf("items %s, error %v", got, err)
	}
	if err := system.DockSelect("새 창"); err != nil {
		t.Fatal(err)
	}
	<-ran
	if err := system.DockSelect("Quit"); err == nil || err.Error() != `Dock menu has no item "Quit"` {
		t.Fatalf("unknown item: %v", err)
	}
}
