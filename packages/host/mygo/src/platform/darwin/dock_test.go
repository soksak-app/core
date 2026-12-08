//go:build darwin

package darwin

import (
	"fmt"
	"os"
	"runtime"
	"testing"
	"unsafe"

	"github.com/egoist/mygo"

	"github.com/soksak-app/core/packages/host/mygo/src/platform/darwin/bindings"
)

// The tests run while the application of mygo runs on the main thread: mygo sets the Dock menu in a step of its main thread, which
// waits for the run loop.
func init() { runtime.LockOSThread() }

func TestMain(m *testing.M) {
	mygo.App.SetActivationPolicy(mygo.ActivationPolicyProhibited)
	mygo.App.WhenReady(func() { go func() { os.Exit(m.Run()) }() })
	if err := mygo.App.Run(); err != nil {
		fmt.Fprintln(os.Stderr, "the application did not run:", err)
		os.Exit(1)
	}
	fmt.Fprintln(os.Stderr, "the application ended before the tests ended")
	os.Exit(1)
}

// The Dock menu that the layer installs holds the new window item with the title of the host, whose click runs the new window
// function; a title that is empty or not UTF-8 is refused with an error text in native memory and changes no menu.
// contract: mygo.framework.dock-menu-has-the-new-window-item
func TestTheDockMenuHoldsTheNewWindowItemOfTheHost(t *testing.T) {
	library, err := nativeLibrary()
	if err != nil {
		t.Fatal(err)
	}
	functions, err := bindings.Functions(library)
	if err != nil {
		t.Fatal(err)
	}
	opened := 0
	install := installDockMenu(functions, func() { opened++ })
	for _, refused := range []string{"", "\xff"} {
		title := functions.CString(refused)
		failure := install(nil, title)
		functions.Free(unsafe.Pointer(title))
		if failure == nil {
			t.Fatalf("the title %q was accepted", refused)
		}
		if text := functions.GoString(failure); text != "the new window item has no title that is UTF-8 text" {
			t.Fatalf("the title %q was refused with %q", refused, text)
		}
		functions.Free(unsafe.Pointer(failure))
	}
	if mygo.App.Dock.Menu() != nil {
		t.Fatal("a refused title installed a Dock menu")
	}
	title := functions.CString("New Window")
	defer functions.Free(unsafe.Pointer(title))
	if failure := install(nil, title); failure != nil {
		t.Fatalf("the title was refused with %q", functions.GoString(failure))
	}
	items := mygo.App.Dock.Menu().Items()
	if len(items) != 1 || items[0].Label != "New Window" {
		t.Fatalf("the Dock menu holds %d items, want the new window item", len(items))
	}
	items[0].Click(items[0], nil)
	if opened != 1 {
		t.Fatalf("the click of the item opened %d windows, want one", opened)
	}
}
