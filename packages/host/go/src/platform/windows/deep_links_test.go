//go:build windows

package windows

import (
	"os"
	"runtime"
	"testing"
	"unicode/utf16"

	"golang.org/x/sys/windows/registry"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// contract: platform.windows.deep-links.later-start-delivers-its-address
func TestALaterStartDeliversItsAddressToTheRunningProcess(t *testing.T) {
	// The window belongs to the thread that creates it, and a send to a window of the same thread runs its procedure at once.
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	const identifier = "app.soksak.test.deeplinks.go"
	const scheme = "soksak-test-deeplinks-go"
	t.Cleanup(func() {
		for _, path := range []string{`Software\Classes\` + scheme + `\shell\open\command`, `Software\Classes\` + scheme + `\shell\open`,
			`Software\Classes\` + scheme + `\shell`, `Software\Classes\` + scheme} {
			if err := registry.DeleteKey(registry.CURRENT_USER, path); err != nil {
				t.Errorf("remove %s: %v", path, err)
			}
		}
	})
	var opened []string
	system := implementation{}
	start, err := system.ReceiveDeepLinks(identifier, scheme, "", func(url string) { opened = append(opened, url) })
	if err != nil || start != platform.DeepLinksReceived {
		t.Fatalf("first start: %v, %v", start, err)
	}
	key, err := registry.OpenKey(registry.CURRENT_USER, `Software\Classes\`+scheme+`\shell\open\command`, registry.QUERY_VALUE)
	if err != nil {
		t.Fatal(err)
	}
	command, _, err := key.GetStringValue("")
	key.Close()
	program, _ := os.Executable()
	if err != nil || command != `"`+program+`" "%1"` {
		t.Fatalf("command %q, error %v", command, err)
	}
	if start, err := system.ReceiveDeepLinks(identifier, scheme, "", nil); err != nil || start != platform.DeepLinksElsewhere {
		t.Fatalf("later start without an address: %v, %v", start, err)
	}
	address := "soksak://core/window.new?name=새 창"
	if start, err := system.ReceiveDeepLinks(identifier, scheme, address, nil); err != nil || start != platform.DeepLinkDelivered {
		t.Fatalf("later start with an address: %v, %v", start, err)
	}
	if len(opened) != 1 || opened[0] != address {
		t.Fatalf("opened %q, want %q", opened, address)
	}
}

// An address that another process sent is delivered as its text, and units that are no UTF-16 text, a code unit without its pair,
// are refused with the reason, which the deep link window records.
// contract: platform.windows.deep-links.address-that-is-no-text-is-refused
func TestAnAddressWithoutAPairOfACodeUnitIsRefused(t *testing.T) {
	want := "soksak://core/open?path=測\U0001F600"
	if address, err := deepLinkAddress(utf16.Encode([]rune(want))); err != nil || address != want {
		t.Fatalf("address %q, %v; want %q", address, err, want)
	}
	_, err := deepLinkAddress([]uint16{0x0073, 0xD83D, 0x0061})
	if wantErr := "an address of another process is no UTF-16 text: the code unit 0xd83d at 1 has no pair"; err == nil || err.Error() != wantErr {
		t.Fatalf("error %v, want %q", err, wantErr)
	}
}
