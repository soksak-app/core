//go:build windows

package windows

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"testing"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

// standardErrorChild names the file that the child of the test makes its standard error.
const standardErrorChild = "SOKSAK_STANDARD_ERROR_FILE"

// contract: platform.windows.stderr.replaced-for-every-writer
func TestTheReplacedStandardErrorTakesEveryWriter(t *testing.T) {
	if path := os.Getenv(standardErrorChild); path != "" {
		writeStandardError(path)
		return
	}
	path := filepath.Join(t.TempDir(), "host.stderr")
	child := exec.Command(os.Args[0], "-test.run=^TestTheReplacedStandardErrorTakesEveryWriter$")
	child.Env = append(os.Environ(), standardErrorChild+"="+path)
	if output, err := child.CombinedOutput(); err != nil {
		t.Fatalf("child: %v: %s", err, output)
	}
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	want := "before\nos.Stderr\nruntime\nhandle\nC runtime\n"
	if string(data) != want {
		t.Fatalf("the standard error file holds %q, want %q", data, want)
	}
}

// writeStandardError runs in the child: it makes the file at path its standard error and writes one line through each writer.
func writeStandardError(path string) {
	file, err := os.OpenFile(path, os.O_CREATE|os.O_APPEND|os.O_WRONLY, 0o600)
	if err != nil {
		panic(err)
	}
	if _, err := file.WriteString("before\n"); err != nil {
		panic(err)
	}
	if err := (implementation{}).ReplaceStandardError(file); err != nil {
		panic(err)
	}
	if err := file.Close(); err != nil {
		panic(err)
	}
	fmt.Fprintln(os.Stderr, "os.Stderr")
	println("runtime")
	handle, err := sys.GetStdHandle(sys.STD_ERROR_HANDLE)
	if err != nil {
		panic(err)
	}
	line := []byte("handle\n")
	var written uint32
	if err := sys.WriteFile(handle, line, &written, nil); err != nil {
		panic(err)
	}
	text := []byte("C runtime\n")
	if result, _, err := sys.NewLazySystemDLL("ucrtbase.dll").NewProc("_write").Call(2, uintptr(unsafe.Pointer(&text[0])), uintptr(len(text))); int32(result) != int32(len(text)) {
		panic(fmt.Sprintf("_write returned %d: %v", int32(result), err))
	}
}
