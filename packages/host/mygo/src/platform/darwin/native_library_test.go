//go:build darwin

package darwin

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// The native library of a test process is the absolute regular file that SOKSAK_NATIVE_LIBRARY names, and a relative path, an empty
// value, a folder and a missing file are refused with the path.
// contract: mygo.darwin.native-library-is-the-declared-file
func TestTheNativeLibraryPathIsTheDeclaredRegularFile(t *testing.T) {
	folder := t.TempDir()
	file := filepath.Join(folder, "libsoksak-darwin.dylib")
	if err := os.WriteFile(file, []byte("library"), 0o600); err != nil {
		t.Fatal(err)
	}
	for _, refused := range []struct{ value, want string }{
		{"", "SOKSAK_NATIVE_LIBRARY must name an absolute native library path"},
		{"libsoksak-darwin.dylib", "SOKSAK_NATIVE_LIBRARY must name an absolute native library path"},
		{folder, "native library " + folder + " is not a regular file"},
		{filepath.Join(folder, "missing.dylib"), "native library " + filepath.Join(folder, "missing.dylib") + ": "},
	} {
		t.Setenv("SOKSAK_NATIVE_LIBRARY", refused.value)
		if path, err := nativeLibraryPath(); err == nil || !strings.HasPrefix(err.Error(), refused.want) {
			t.Errorf("SOKSAK_NATIVE_LIBRARY=%q gave %q, %v; want the error %q", refused.value, path, err, refused.want)
		}
	}
	t.Setenv("SOKSAK_NATIVE_LIBRARY", file)
	if path, err := nativeLibraryPath(); err != nil || path != file {
		t.Fatalf("SOKSAK_NATIVE_LIBRARY=%q gave %q, %v; want the file", file, path, err)
	}
}

// A symbol that the loaded library does not export is refused with its name, and the refusal of the callback table by the library
// is an error with the text of the library.
// contract: mygo.darwin.native-library-is-the-declared-file
func TestTheNativeLibraryRefusesAMissingSymbolAndReportsACallbackRefusal(t *testing.T) {
	library, err := nativeLibrary()
	if err != nil {
		t.Fatal(err)
	}
	if address, err := requiredSymbol(library, "sp_host_callbacks_install"); err != nil || address == 0 {
		t.Fatalf("the install function of the callbacks answered %#x, %v", address, err)
	}
	if _, err := requiredSymbol(library, "sp_no_such_function"); err == nil || !strings.HasPrefix(err.Error(), "native API sp_no_such_function: ") {
		t.Fatalf("a missing symbol answered %v, want its name", err)
	}
	if err := callbackInstallError(nil); err != nil {
		t.Fatalf("an accepted callback table answered %v", err)
	}
	text := []byte("the table is installed already\x00")
	if err := callbackInstallError(&text[0]); err == nil || err.Error() != "native callback registration: the table is installed already" {
		t.Fatalf("a refused callback table answered %v", err)
	}
}
