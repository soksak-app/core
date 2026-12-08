//go:build windows

package windows

import (
	"context"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"unsafe"

	"github.com/Microsoft/go-winio"
	"golang.org/x/sys/windows"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// newSection creates a section of the paging file of size bytes whose first bytes are content, as a supplier creates its transfer
// image, and closes it when the test ends.
func newSection(t *testing.T, size int, content []byte) windows.Handle {
	t.Helper()
	section, err := windows.CreateFileMapping(windows.InvalidHandle, nil, windows.PAGE_READWRITE, 0, uint32(size), nil)
	if err != nil {
		t.Fatalf("CreateFileMapping: %v", err)
	}
	t.Cleanup(func() { windows.CloseHandle(section) })
	view, err := windows.MapViewOfFile(section, windows.FILE_MAP_WRITE, 0, 0, uintptr(size))
	if err != nil {
		t.Fatalf("MapViewOfFile: %v", err)
	}
	copy(unsafe.Slice(viewBytes(view), size), content)
	if err := windows.UnmapViewOfFile(view); err != nil {
		t.Fatalf("UnmapViewOfFile: %v", err)
	}
	return section
}

// viewBytes gives the address of a mapped view as a pointer. MapViewOfFile answers the address as an integer, and it passes through
// memory, because no conversion of an integer to a pointer is valid.
func viewBytes(view uintptr) *byte { return *(**byte)(unsafe.Pointer(&view)) }

// ownSupplier is this test process as the supplier of its transfer images, closed when the test ends.
func ownSupplier(t *testing.T) platform.ImageSupplier {
	t.Helper()
	supplier, err := (implementation{}).ChildImageSupplier(os.Getpid())
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := supplier.Close(); err != nil {
			t.Error(err)
		}
	})
	return supplier
}

// readImage reads the first n bytes of the taken section through a read-only view.
func readImage(t *testing.T, image *os.File, n int) []byte {
	t.Helper()
	view, err := windows.MapViewOfFile(windows.Handle(image.Fd()), windows.FILE_MAP_READ, 0, 0, uintptr(n))
	if err != nil {
		t.Fatalf("MapViewOfFile of the taken section: %v", err)
	}
	defer windows.UnmapViewOfFile(view)
	return append([]byte(nil), unsafe.Slice(viewBytes(view), n)...)
}

// The decision of the host that calls this taking is checked on every system
// (images.transfer.section-token-is-decided-through-the-platform-ports).
// contract: platform.windows.image.section-is-taken-from-its-supplier
// contract: images.transfer.section-token-takes-the-section-of-its-supplier
func TestASectionIsTakenFromItsSupplier(t *testing.T) {
	section := newSection(t, 4*4*2, []byte{1, 2, 3, 4})
	image, refusal := (implementation{}).TakeImageSection(ownSupplier(t), uint64(section), 4, 2)
	if refusal != nil {
		t.Fatalf("the section was refused: %+v", refusal)
	}
	defer image.Close()
	if windows.Handle(image.Fd()) == section {
		t.Fatal("the transfer image is the handle of the supplier, not a duplicate")
	}
	if got := readImage(t, image, 4); string(got) != string([]byte{1, 2, 3, 4}) {
		t.Fatalf("the taken section holds %v, want the bytes of the supplier", got)
	}
	// The duplicate has no write access, so a writable view of it is refused.
	if view, err := windows.MapViewOfFile(windows.Handle(image.Fd()), windows.FILE_MAP_WRITE, 0, 0, 4); err == nil {
		windows.UnmapViewOfFile(view)
		t.Fatal("the taken section can be mapped for writing")
	}
}

// contract: platform.windows.image.section-is-taken-from-its-supplier
func TestAServiceSuppliesItsSectionsThroughItsPipe(t *testing.T) {
	address := fmt.Sprintf(`\\.\pipe\soksak-test-image-supplier-%d`, os.Getpid())
	listener, err := winio.ListenPipe(address, nil)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	accepted := make(chan error, 1)
	go func() {
		conn, err := listener.Accept()
		if err == nil {
			defer conn.Close()
		}
		accepted <- err
	}()
	conn, err := winio.DialPipeContext(context.Background(), address)
	if err != nil {
		t.Fatal(err)
	}
	defer conn.Close()
	if err := <-accepted; err != nil {
		t.Fatal(err)
	}
	// This process is the server of the pipe, so the supplier of the connection is this process.
	supplier, err := (implementation{}).ServiceImageSupplier(conn)
	if err != nil {
		t.Fatal(err)
	}
	defer supplier.Close()
	section := newSection(t, 4*4*1, []byte{9})
	image, refusal := (implementation{}).TakeImageSection(supplier, uint64(section), 4, 1)
	if refusal != nil {
		t.Fatalf("the section of the service was refused: %+v", refusal)
	}
	defer image.Close()
	if got := readImage(t, image, 1); got[0] != 9 {
		t.Fatalf("the taken section holds %v, want the byte of the service", got)
	}
}

// contract: platform.windows.image.section-refusals
func TestASectionIsRefusedByItsChecks(t *testing.T) {
	supplier := ownSupplier(t)
	refused := func(name string, handle windows.Handle, width, height int, reason, text string) {
		t.Helper()
		image, refusal := (implementation{}).TakeImageSection(supplier, uint64(handle), width, height)
		if image != nil {
			image.Close()
			t.Fatalf("%s was taken, want %s", name, reason)
		}
		if refusal == nil || refusal.Reason != reason || !strings.Contains(refusal.Text, text) {
			t.Fatalf("%s was refused with %+v, want %s naming %q", name, refusal, reason, text)
		}
	}

	// A section of 4 × 4 × 2 bytes holds one page, which also holds 4 × 4 × 3 bytes, so the section of another size spans two pages.
	refused("a section of another size", newSection(t, int(2*pageSize), nil), 4, 3, "size",
		fmt.Sprintf("holds %d bytes, not 4 × 4 × 3 = 48 rounded up to the page size %d = %d", 2*pageSize, pageSize, pageSize))
	refused("a frame without a width", newSection(t, 16, nil), 0, 4, "size", "outside 1 to 32767")

	path := filepath.Join(t.TempDir(), "frame")
	if err := os.WriteFile(path, make([]byte, 32), 0o600); err != nil {
		t.Fatal(err)
	}
	// The access rights of a section, SECTION_QUERY and SECTION_MAP_READ, are FILE_READ_DATA and FILE_APPEND_DATA of a file, so the
	// handle of a file opened for reading and writing is duplicated and found to be no section; a file opened only for reading lacks
	// FILE_APPEND_DATA and is refused at the duplication, as the Rust test states.
	file, err := os.OpenFile(path, os.O_RDWR, 0)
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	refused("the handle of a file", windows.Handle(file.Fd()), 4, 2, "unsupported", "names no section")
	fileSection, err := windows.CreateFileMapping(windows.Handle(file.Fd()), nil, windows.PAGE_READONLY, 0, 0, nil)
	if err != nil {
		t.Fatalf("CreateFileMapping of a file: %v", err)
	}
	defer windows.CloseHandle(fileSection)
	refused("a section of a file", fileSection, 4, 2, "unsupported", "section of a file")

	// The value 0 is the null handle, which names no object in any process.
	refused("the null handle", 0, 4, 2, "notFound", "cannot be duplicated")
}
