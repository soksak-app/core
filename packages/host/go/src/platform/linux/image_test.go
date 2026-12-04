//go:build linux

package linux

import (
	"errors"
	"io"
	"net"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"unsafe"

	"golang.org/x/sys/unix"
)

// Linux has no lease mode, so a region with a receiver of released frames is refused before the library, and a region that the
// library refuses is an error of the host and not a nil handle.
func TestARegionInTheLeaseModeAndARefusedRegionAreErrors(t *testing.T) {
	saved := imageCreate
	t.Cleanup(func() { imageCreate = saved })
	called := false
	imageCreate = func(unsafe.Pointer, string, uintptr, uintptr) unsafe.Pointer {
		called = true
		return nil
	}
	surface := unsafe.Pointer(new(byte))
	_, err := (implementation{}).CreateImage(surface, "leased", func(string) {}, func(uint64, uint64, int) {})
	if err == nil || !strings.Contains(err.Error(), "lease") || called {
		t.Fatalf("a region in the lease mode answered %v and reached the library %t, want the lease refusal before it", err, called)
	}
	if image, err := (implementation{}).CreateImage(surface, "screen", func(string) {}, nil); err == nil {
		t.Fatalf("a refused region answered %p without an error", image)
	}
}

// The events of a region reach its receiver until the region closes, and a presentation that the library refuses carries the
// reason of the library without a nonce, because a memfd token has none.
func TestARegionGivesItsEventsAndTheReasonOfARefusedFrame(t *testing.T) {
	savedCreate, savedPresent, savedError, savedClose := imageCreate, mainSpRegionPresent, mainSpRegionLastError, mainSpRegionClose
	savedCopy, savedFree := strdup, free
	t.Cleanup(func() {
		imageCreate, mainSpRegionPresent, mainSpRegionLastError, mainSpRegionClose = savedCreate, savedPresent, savedError, savedClose
		strdup, free = savedCopy, savedFree
	})
	region := unsafe.Pointer(new(byte))
	var context uintptr
	imageCreate = func(_ unsafe.Pointer, _ string, given, lease uintptr) unsafe.Pointer {
		if lease != 0 {
			t.Fatalf("the library received the lease %d, want none", lease)
		}
		context = given
		return region
	}
	var nonces []*byte
	mainSpRegionPresent = func(_ unsafe.Pointer, _ uint32, nonce *byte, _, _, _ float64, _, _ uint64, _ int32) bool {
		nonces = append(nonces, nonce)
		return false
	}
	mainSpRegionLastError = func(unsafe.Pointer) *byte { return text("size") }
	free = func(unsafe.Pointer) {}
	mainSpRegionClose = func(unsafe.Pointer) {}
	var events []string
	image, err := (implementation{}).CreateImage(unsafe.Pointer(new(byte)), "screen", func(json string) { events = append(events, json) }, nil)
	if err != nil {
		t.Fatal(err)
	}
	imageChanged(context, text(`{"reason":"size"}`))
	if len(events) != 1 || events[0] != `{"reason":"size"}` {
		t.Fatalf("the receiver got %q, want the event of the region", events)
	}
	err = (implementation{}).PresentImage(image, 7, [16]byte{1}, 10, 10, 1, 1, 2, 3)
	if err == nil || err.Error() != "size" || len(nonces) != 1 || nonces[0] != nil {
		t.Fatalf("the refused frame answered %v with the nonces %v, want the reason size without a nonce", err, nonces)
	}
	(implementation{}).CloseImage(image)
	if _, open := images[image]; open {
		t.Fatal("the closed region keeps its receiver")
	}
}

// A receive of a persistent connection returns the transfer image with the receive that ends in the line of the image, also when
// that receive returns a line without an image before it, and no image with the other lines
// (docs/spec/native-surfaces.md#image-frames-on-linux).
func TestAFrameLineBringsItsTransferImage(t *testing.T) {
	address := filepath.Join(t.TempDir(), "service.sock")
	listener, err := net.Listen("unix", address)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	conn, err := net.Dial("unix", address)
	if err != nil {
		t.Fatal(err)
	}
	defer conn.Close()
	accepted, err := listener.Accept()
	if err != nil {
		t.Fatal(err)
	}
	supplier := accepted.(*net.UnixConn)
	image, err := unix.MemfdCreate("soksak-image-test", unix.MFD_ALLOW_SEALING)
	if err != nil {
		t.Fatal(err)
	}
	defer unix.Close(image)
	// The lines are written before the first receive, so the receive that brings the image also returns the line before it.
	if _, err := supplier.Write([]byte("{\"line\":1}\n")); err != nil {
		t.Fatal(err)
	}
	if _, _, err := supplier.WriteMsgUnix([]byte("{\"line\":2}\n"), unix.UnixRights(image), nil); err != nil {
		t.Fatal(err)
	}
	if _, err := supplier.Write([]byte("{\"line\":3}\n")); err != nil {
		t.Fatal(err)
	}
	supplier.Close()
	var received []byte
	var brought *os.File
	broughtEnd := 0
	for {
		buffer := make([]byte, 1024)
		read, file, err := (implementation{}).ReceiveService(conn, buffer)
		if err != nil && !errors.Is(err, io.EOF) {
			t.Fatal(err)
		}
		if read == 0 {
			break
		}
		received = append(received, buffer[:read]...)
		if file != nil {
			if brought != nil {
				t.Fatal("the connection brought more than one transfer image")
			}
			brought, broughtEnd = file, len(received)
		}
	}
	if string(received) != "{\"line\":1}\n{\"line\":2}\n{\"line\":3}\n" {
		t.Fatalf("the connection brought %q", received)
	}
	if brought == nil {
		t.Fatal("the line of the image came without its transfer image")
	}
	defer brought.Close()
	// The receive of the image ends in the second line, so the image belongs to that line.
	if second := len("{\"line\":1}\n"); broughtEnd <= second || broughtEnd > second+len("{\"line\":2}\n") {
		t.Fatalf("the receive of the image ended at byte %d, outside the second line", broughtEnd)
	}
	var want, got unix.Stat_t
	if err := unix.Fstat(image, &want); err != nil {
		t.Fatal(err)
	}
	if err := unix.Fstat(int(brought.Fd()), &got); err != nil {
		t.Fatal(err)
	}
	if got.Ino != want.Ino {
		t.Fatalf("the transfer image names the inode %d, want %d", got.Ino, want.Ino)
	}
}
