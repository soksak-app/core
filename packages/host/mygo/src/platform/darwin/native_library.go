//go:build darwin

package darwin

import common "github.com/soksak-app/core/packages/host/go/src/platform/darwin"

// The loader of the native library is the one of the common darwin module (NativeLibrary), which the Wails adapter shares.

func nativeLibrary() (uintptr, error) { return common.NativeLibrary() }

func nativeLibraryPath() (string, error) { return common.NativeLibraryPath() }

func requiredSymbol(library uintptr, name string) (uintptr, error) {
	return common.RequiredSymbol(library, name)
}
