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

// A region in the lease mode gives the library the receiver of its released frames, which receives each frame that the library
// releases until the region closes, and a region that the library refuses is an error of the host and not a nil handle.
// contract: platform.linux.lease-region-gives-its-released-frames
func TestARegionInTheLeaseModeReceivesItsReleasedFramesAndARefusedRegionIsAnError(t *testing.T) {
	savedCreate, savedClose := imageCreate, mainSpRegionClose
	t.Cleanup(func() { imageCreate, mainSpRegionClose = savedCreate, savedClose })
	region := unsafe.Pointer(new(byte))
	var lease uintptr
	imageCreate = func(_ unsafe.Pointer, _ string, _, given uintptr) unsafe.Pointer {
		lease = given
		return region
	}
	var released [][3]uint64
	image, err := (implementation{}).CreateImage(unsafe.Pointer(new(byte)), "leased", func(string) {},
		func(generation, raster uint64, sequence int) {
			released = append(released, [3]uint64{generation, raster, uint64(sequence)})
		})
	if err != nil || lease == 0 {
		t.Fatalf("a region in the lease mode answered %v and gave the library the lease %d, want a region with a lease", err, lease)
	}
	// The library releases the presented frame in the close, before the close returns.
	mainSpRegionClose = func(unsafe.Pointer) { imageReleased(lease, 4, 5, 6) }
	imageReleased(lease, 4, 5, 3)
	(implementation{}).CloseImage(image)
	if len(released) != 2 || released[0] != [3]uint64{4, 5, 3} || released[1] != [3]uint64{4, 5, 6} {
		t.Fatalf("the receiver of the lease got %v, want the frames 3 and 6 of the generation 4 and the raster 5", released)
	}
	if _, open := leases[image]; open {
		t.Fatal("the closed region keeps the receiver of its lease")
	}
	imageCreate = func(unsafe.Pointer, string, uintptr, uintptr) unsafe.Pointer { return nil }
	if image, err := (implementation{}).CreateImage(unsafe.Pointer(new(byte)), "screen", func(string) {}, nil); err == nil {
		t.Fatalf("a refused region answered %p without an error", image)
	}
}

// The events of a region reach its receiver until the region closes, and a presentation that the library refuses carries the
// reason of the library without a nonce, because a memfd token has none.
// contract: platform.linux.refused-frame-answers-the-reason-of-the-library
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
// contract: images.linux.frame-line-brings-its-transfer-image
func TestAFrameLineBringsItsTransferImage(t *testing.T) {
	address := serviceAddress(t)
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

// A receive that recvmsg fails gives no byte and an error that names the receive of the service. The supplier closes the
// connection while bytes of the host wait unread in its socket, so the kernel resets the connection and recvmsg fails with
// ECONNRESET (unix(7)).
// contract: platform.linux.failed-service-receive-names-the-receive
func TestAFailedReceiveOfTheServiceIsAnErrorThatNamesTheReceive(t *testing.T) {
	address := serviceAddress(t)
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
	supplier, err := listener.Accept()
	if err != nil {
		t.Fatal(err)
	}
	if _, err := conn.Write([]byte("{\"unread\":true}\n")); err != nil {
		t.Fatal(err)
	}
	supplier.Close()
	read, file, err := (implementation{}).ReceiveService(conn, make([]byte, 1024))
	if file != nil {
		file.Close()
		t.Error("the failed receive brought a transfer image")
	}
	if read != 0 {
		t.Errorf("the failed receive gave a byte count of %d, want 0", read)
	}
	if err == nil || !strings.HasPrefix(err.Error(), "cannot receive from the service: ") || !errors.Is(err, unix.ECONNRESET) {
		t.Fatalf("the failed receive gave the error %v, want a reset that names the receive of the service", err)
	}
}

// serviceAddress is the address of a socket of the service in a new folder directly under the temporary folder. The folder of
// t.TempDir holds the name of the test, so the address of a test with a long name passes the 108 bytes of sun_path (unix(7)) and
// bind fails with EINVAL.
func serviceAddress(t *testing.T) string {
	t.Helper()
	folder, err := os.MkdirTemp("", "service")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := os.RemoveAll(folder); err != nil {
			t.Error(err)
		}
	})
	return filepath.Join(folder, "s")
}
