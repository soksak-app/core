//go:build linux

package linux_test

// Tests of the image frames of the Go host library over the receive and the token kind of the Linux module. The host library
// imports the module, so the tests that call the library lie in the external test package of the module, and they run only on
// Linux, the one platform whose receive brings a transfer image with a line (docs/spec/native-surfaces.md#image-frames-on-linux).

import (
	"encoding/json"
	"errors"
	"net"
	"os"
	"reflect"
	"testing"
	"unsafe"

	"golang.org/x/sys/unix"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/platform/linux"
)

// imageOwner is the owner of the sidecar of a test region; the decision of a frame calls none of its functions.
type imageOwner struct{}

func (imageOwner) ProjectRoot() string                       { return "" }
func (imageOwner) Emit(string, ...any)                       {}
func (imageOwner) DeliverSidecarMessage(host.SidecarMessage) {}

// serviceConnection is the connection of the host to a socket of the service and the connection of the supplier at that socket.
func serviceConnection(t *testing.T) (net.Conn, *net.UnixConn) {
	t.Helper()
	listener, err := net.Listen("unix", linux.ServiceAddress(t))
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	conn, err := net.Dial("unix", listener.Addr().String())
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { conn.Close() })
	accepted, err := listener.Accept()
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { accepted.Close() })
	return conn, accepted.(*net.UnixConn)
}

// transferImage is a memfd of a transfer image of width × 4 × height bytes.
func transferImage(t *testing.T, width, height int) *os.File {
	t.Helper()
	descriptor, err := unix.MemfdCreate("soksak-image-test", unix.MFD_ALLOW_SEALING)
	if err != nil {
		t.Fatal(err)
	}
	file := os.NewFile(uintptr(descriptor), "soksak-image-test")
	if err := file.Truncate(int64(width * 4 * height)); err != nil {
		file.Close()
		t.Fatal(err)
	}
	return file
}

// inode is the inode of the file of a descriptor, which names a transfer image in every process that holds it.
func inode(t *testing.T, file *os.File) uint64 {
	t.Helper()
	var status unix.Stat_t
	if err := unix.Fstat(int(file.Fd()), &status); err != nil {
		t.Fatal(err)
	}
	return status.Ino
}

// A line of a persistent connection comes with the transfer image of the receive that ended in it, also when that receive returned
// a line before it, and a line that came with two transfer images violates the transport
// (docs/spec/native-surfaces.md#image-frames-on-linux).
// contract: images.linux.frame-line-brings-its-transfer-image
func TestAFrameLineBringsItsTransferImage(t *testing.T) {
	conn, supplier := serviceConnection(t)
	image := transferImage(t, 2, 2)
	defer image.Close()
	// The lines are written before the first receive, so the receive that brings the image also returns the line before it.
	if _, err := supplier.Write([]byte("{\"line\":1}\n")); err != nil {
		t.Fatal(err)
	}
	if _, _, err := supplier.WriteMsgUnix([]byte("{\"line\":2}\n"), unix.UnixRights(int(image.Fd())), nil); err != nil {
		t.Fatal(err)
	}
	if _, err := supplier.Write([]byte("{\"line\":3}\n")); err != nil {
		t.Fatal(err)
	}
	supplier.Close()
	lines, err := host.NewReceivedLines(conn)
	if err != nil {
		t.Fatal(err)
	}
	var got []string
	var images []uint64
	for {
		line, brought, end, err := lines.ReadLine(1024)
		if err != nil {
			t.Fatal(err)
		}
		if end == host.LineEnded {
			break
		}
		if end != host.LineComplete {
			t.Fatalf("the connection ended with %v", end)
		}
		got = append(got, string(line))
		if brought == nil {
			images = append(images, 0)
			continue
		}
		images = append(images, inode(t, brought))
		brought.Close()
	}
	if want := []string{`{"line":1}`, `{"line":2}`, `{"line":3}`}; !reflect.DeepEqual(got, want) {
		t.Fatalf("the lines came as %q, want %q", got, want)
	}
	if want := []uint64{0, inode(t, image), 0}; !reflect.DeepEqual(images, want) {
		t.Fatalf("the lines came with the inodes %v, want only the second with the inode of the transfer image", images)
	}

	conn, supplier = serviceConnection(t)
	first, second := transferImage(t, 2, 2), transferImage(t, 2, 2)
	defer first.Close()
	defer second.Close()
	if _, _, err := supplier.WriteMsgUnix([]byte("{\"line\":"), unix.UnixRights(int(first.Fd())), nil); err != nil {
		t.Fatal(err)
	}
	if _, _, err := supplier.WriteMsgUnix([]byte("1}\n"), unix.UnixRights(int(second.Fd())), nil); err != nil {
		t.Fatal(err)
	}
	supplier.Close()
	lines, err = host.NewReceivedLines(conn)
	if err != nil {
		t.Fatal(err)
	}
	var violation platform.ErrTransportViolation
	if _, _, _, err := lines.ReadLine(1024); !errors.As(err, &violation) {
		t.Fatalf("a line with two transfer images answered %v, want a violation of the transport", err)
	}
}

// A memfd token presents the transfer image of its line, a memfd token without one is answered notFound, and a token of another
// kind than memfd is answered unsupported on Linux (docs/spec/native-surfaces.md#image-frames-on-linux).
// contract: images.linux.memfd-frame-presents-its-transfer-image
func TestAMemfdFramePresentsTheTransferImageOfItsLine(t *testing.T) {
	images := host.NewImages()
	key := host.ImageKey{Surface: "tab-1", Name: "view"}
	var handle int
	if err := images.Reserve(key, &host.ImageOwner{SidecarName: "supplier", SidecarOwner: imageOwner{}}); err != nil {
		t.Fatal(err)
	}
	if !images.Set(key, unsafe.Pointer(&handle)) {
		t.Fatal("image was not attached")
	}
	raster, err := images.ConfigureRaster(key, 4, 2, 1, true)
	if err != nil || raster == nil {
		t.Fatalf("configure image: %+v, %v", raster, err)
	}
	envelope := func(token map[string]any, sequence int) host.MessageBody {
		body, err := json.Marshal(map[string]any{"image": map[string]any{
			"name": "view", "token": token, "width": 4, "height": 2, "scale": 1.0, "format": "bgra8",
			"generation": raster.Generation, "raster": raster.Raster, "sequence": sequence,
		}})
		if err != nil {
			t.Fatal(err)
		}
		return host.ReadMessageBody(body)
	}

	if reply, ok := host.Decide(envelope(map[string]any{"kind": "memfd"}, 1), "supplier", "tab-1", images).(*host.Reply); !ok || reply.Reason != "notFound" {
		t.Fatalf("a memfd token without a transfer image was decided %+v, want notFound", reply)
	}
	iosurface := map[string]any{"kind": "iosurface-global", "id": uint32(7), "nonce": "AAAAAAAAAAAAAAAAAAAAAA=="}
	if reply, ok := host.Decide(envelope(iosurface, 2), "supplier", "tab-1", images).(*host.Reply); !ok || reply.Reason != "unsupported" {
		t.Fatalf("an IOSurface token on Linux was decided %+v, want unsupported", reply)
	}

	image := transferImage(t, 4, 2)
	defer image.Close()
	body := envelope(map[string]any{"kind": "memfd"}, 3)
	body.GiveTransferImage(image)
	present, ok := host.Decide(body, "supplier", "tab-1", images).(*host.Present)
	if !ok || present.Image != image || present.ID != uint32(image.Fd()) {
		t.Fatalf("the memfd frame with its transfer image was decided %+v, want a present of the image", present)
	}
}
