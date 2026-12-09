//go:build darwin

package darwin

import (
	"fmt"
	"os"
	"path/filepath"
	"sync"

	"github.com/ebitengine/purego"
)

// The process owns the loaded code and its callback addresses until exit.
var nativeLibraryOnce sync.Once
var nativeLibraryHandle uintptr
var nativeLibraryError error

// NativeLibrary loads libsoksak-darwin.dylib once: the file that SOKSAK_NATIVE_LIBRARY names, or Contents/Frameworks of the bundle of the
// executable. Every host of darwin (mygo, the Wails adapter) loads it through this function, so a process holds one handle.
func NativeLibrary() (uintptr, error) {
	nativeLibraryOnce.Do(func() {
		path, err := NativeLibraryPath()
		if err != nil {
			nativeLibraryError = err
			return
		}
		nativeLibraryHandle, nativeLibraryError = purego.Dlopen(path, purego.RTLD_NOW|purego.RTLD_LOCAL)
		if nativeLibraryError != nil {
			nativeLibraryError = fmt.Errorf("load native library %s: %w", path, nativeLibraryError)
		}
	})
	return nativeLibraryHandle, nativeLibraryError
}

// NativeLibraryPath is the path of the native library that NativeLibrary loads.
func NativeLibraryPath() (string, error) {
	path, specified := os.LookupEnv("SOKSAK_NATIVE_LIBRARY")
	if specified {
		if path == "" || !filepath.IsAbs(path) {
			return "", fmt.Errorf("SOKSAK_NATIVE_LIBRARY must name an absolute native library path")
		}
	} else {
		executable, err := os.Executable()
		if err != nil {
			return "", fmt.Errorf("locate native application executable: %w", err)
		}
		macos := filepath.Dir(executable)
		contents := filepath.Dir(macos)
		bundle := filepath.Dir(contents)
		if !filepath.IsAbs(executable) || filepath.Base(macos) != "MacOS" || filepath.Base(contents) != "Contents" || filepath.Ext(bundle) != ".app" {
			return "", fmt.Errorf("native library requires a standard .app/Contents/MacOS executable or absolute SOKSAK_NATIVE_LIBRARY")
		}
		path = filepath.Join(contents, "Frameworks", "libsoksak-darwin.dylib")
	}
	info, err := os.Stat(path)
	if err != nil {
		return "", fmt.Errorf("native library %s: %w", path, err)
	}
	if !info.Mode().IsRegular() {
		return "", fmt.Errorf("native library %s is not a regular file", path)
	}
	return path, nil
}

// RequiredSymbol resolves name in library and refuses a missing symbol and a null address.
func RequiredSymbol(library uintptr, name string) (uintptr, error) {
	address, err := purego.Dlsym(library, name)
	if err != nil {
		return 0, fmt.Errorf("native API %s: %w", name, err)
	}
	if address == 0 {
		return 0, fmt.Errorf("native API %s has a null address", name)
	}
	return address, nil
}
