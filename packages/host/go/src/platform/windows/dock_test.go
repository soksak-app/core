//go:build windows

package windows

import (
	"fmt"
	"os"
	"runtime"
	"slices"
	"strings"
	"syscall"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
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

var (
	procCreatePopupMenu = user32.NewProc("CreatePopupMenu")
	procAppendMenuW     = user32.NewProc("AppendMenuW")
	procSetPropW        = user32.NewProc("SetPropW")
	procRemovePropW     = user32.NewProc("RemovePropW")
	procDestroyMenu     = user32.NewProc("DestroyMenu")
)

// menuCommands holds the command ids that the window of menuWindow received in WM_COMMAND, in their order; the window procedure runs
// on the thread of the test that made the window.
var menuCommands []uintptr

// menuWindowProcedure records the WM_COMMAND of each item that the window of menuWindow receives.
var menuWindowProcedure = syscall.NewCallback(func(window, message, wParam, lParam uintptr) uintptr {
	if message == wmCommand {
		menuCommands = append(menuCommands, wParam&0xFFFF)
		return 0
	}
	result, _, _ := procDefWindowProcW.Call(window, message, wParam, lParam)
	return result
})

// menuWindowClasses counts the window classes of menuWindow, one for each window, because createWindow registers its class.
var menuWindowClasses int

// menuWindow returns a hidden top-level window of the thread of the test, which the test locks to it, that holds under
// platform.WindowMenuProperty a menu as the framework adapters give it: the File menu with Settings (`Ctrl+,`), a separator, Text Larger
// (`Ctrl+Shift+=`) and a disabled item, with the mnemonic marks of a Windows menu. The window and its menu end with the test.
func menuWindow(t *testing.T) uintptr {
	t.Helper()
	menuWindowClasses++
	window, err := createWindow(fmt.Sprintf("soksak-menu-test-%d", menuWindowClasses), menuWindowProcedure, 0, 0)
	if err != nil {
		t.Fatalf("the test window: %v", err)
	}
	root, _, _ := procCreatePopupMenu.Call()
	file, _, _ := procCreatePopupMenu.Call()
	if root == 0 || file == 0 {
		t.Fatal("the test menus")
	}
	text := func(value string) uintptr {
		pointer, err := sys.UTF16PtrFromString(value)
		if err != nil {
			t.Fatal(err)
		}
		return uintptr(unsafe.Pointer(pointer))
	}
	const mfString, mfGrayed, mfPopup, mfSeparator = 0x0, 0x1, 0x10, 0x800
	for _, item := range []struct {
		menu, flags, id uintptr
		text            string
	}{
		{file, mfString, 7, "&Settings\tCtrl+,"},
		{file, mfSeparator, 0, ""},
		{file, mfString, 8, "Text &Larger\tCtrl+Shift+="},
		{file, mfString | mfGrayed, 9, "Off"},
		{root, mfPopup, file, "&File"},
	} {
		label := uintptr(0)
		if item.text != "" {
			label = text(item.text)
		}
		if ok, _, err := procAppendMenuW.Call(item.menu, item.flags, item.id, label); ok == 0 {
			t.Fatalf("the menu item %q: %v", item.text, err)
		}
	}
	name := text(platform.WindowMenuProperty)
	if ok, _, err := procSetPropW.Call(window, name, root); ok == 0 {
		t.Fatalf("the property of the menu: %v", err)
	}
	t.Cleanup(func() {
		procRemovePropW.Call(window, name)
		procDestroyWindow.Call(window)
		// The root menu destroys its submenus.
		procDestroyMenu.Call(root)
	})
	return window
}

// lockTestThread locks the test to its thread, which owns the windows of the test, for the rest of the test.
func lockTestThread(t *testing.T) {
	runtime.LockOSThread()
	t.Cleanup(runtime.UnlockOSThread)
}

// The application menu is the menu that the framework adapter gives each window, without separators, with the titles that the
// person reads and the keys in the host.menu format; a thread without such a window has no menu.
// contract: platform.windows.menu.reads-the-menu-that-the-window-holds
func TestTheMenuListsTheSubmenusItemsAndKeysOfTheWindowMenu(t *testing.T) {
	lockTestThread(t)
	if items, err := (implementation{}).MenuItems(); err == nil || err.Error() != "application menu: no window of the application holds the application menu" {
		t.Fatalf("a thread without a window menu answered %q, %v", items, err)
	}
	menuWindow(t)
	items, err := implementation{}.MenuItems()
	if err != nil {
		t.Fatal(err)
	}
	if want := `[{"title":"File","items":[{"title":"Settings","key":"cmd+,"},{"title":"Text Larger","key":"shift+cmd+="},{"title":"Off","key":""}]}]`; items != want {
		t.Fatalf("the menu is %s, want %s", items, want)
	}
}

// The key text of a Windows menu becomes the host.menu format: the control key is the command key, the modifiers stand in the
// order opt, shift, cmd, and a modifier that host.menu does not name gives no key.
// contract: platform.windows.menu.reads-the-menu-that-the-window-holds
func TestTheKeyTextOfAWindowsMenuBecomesTheHostMenuFormat(t *testing.T) {
	for text, want := range map[string]string{"Ctrl+,": "cmd+,", "Ctrl+Shift+Z": "shift+cmd+z", "Alt+F4": "opt+F4", "Delete": "Delete", "": "", "Win+K": ""} {
		if got := hostMenuKey(text, "item"); got != want {
			t.Errorf("the key %q is %q, want %q", text, got, want)
		}
	}
	if got := withoutMnemonics("Save && &Quit"); got != "Save & Quit" {
		t.Errorf("the title is %q", got)
	}
}

// host.menu.select sends the window the WM_COMMAND of the item, which the window procedure of the framework runs, and answers after
// it ran; a missing menu, a missing item and a disabled item are refused with their reasons and send nothing.
// contract: platform.windows.menu.select-sends-the-command-of-the-item
func TestTheSelectionSendsTheCommandOfTheItemToTheWindow(t *testing.T) {
	lockTestThread(t)
	window := platform.Window(menuWindow(t))
	menuCommands = nil
	if err := (implementation{}).MenuSelect(window, "File", "Settings"); err != nil {
		t.Fatal(err)
	}
	if !slices.Equal(menuCommands, []uintptr{7}) {
		t.Fatalf("the window received the commands %v", menuCommands)
	}
	for _, refused := range []struct{ menu, title, reason string }{
		{"Edit", "Settings", "the menu is missing"},
		{"File", "Quit", "the item is missing"},
		{"File", "Off", "the item has no action"},
	} {
		want := fmt.Sprintf("window %d application menu %q item %q: %s", window, refused.menu, refused.title, refused.reason)
		if err := (implementation{}).MenuSelect(window, refused.menu, refused.title); err == nil || err.Error() != want {
			t.Errorf("the selection answered %v, want %s", err, want)
		}
	}
	if err := (implementation{}).MenuSelect(0, "File", "Settings"); err == nil || !strings.HasSuffix(err.Error(), "the window is missing") {
		t.Errorf("the selection in no window answered %v", err)
	}
	if !slices.Equal(menuCommands, []uintptr{7}) {
		t.Fatalf("the window received the commands %v", menuCommands)
	}
}
