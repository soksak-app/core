//go:build windows

package windows

// The program files of Windows. Windows keeps no execute bit: a program is a file whose extension is one of PATHEXT, the
// extensions that the command processor and the search of a program run. os.FileMode carries no access list, so the Go host judges
// a program by its extension alone; the Rust host reads the permission bits from the access list (file_mode.rs).

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"unicode/utf16"

	sys "golang.org/x/sys/windows"
)

// defaultProgramExtensions are the program extensions when PATHEXT is not set: the extensions that the command processor runs by
// default.
const defaultProgramExtensions = ".COM;.EXE;.BAT;.CMD"

// programExtension reports whether the extension of path is one of extensions, a PATHEXT list, without regard to letter case. An
// empty list is the default list.
func programExtension(path, extensions string) bool {
	extension := filepath.Ext(path)
	if extension == "" || extension == "." {
		return false
	}
	if extensions == "" {
		extensions = defaultProgramExtensions
	}
	for _, listed := range strings.Split(extensions, ";") {
		if listed != "" && strings.EqualFold(listed, extension) {
			return true
		}
	}
	return false
}

// ExecutableFile reports whether the file is a regular file whose extension is a program extension of PATHEXT, or the error of a PATHEXT
// that is no Unicode text.
func (implementation) ExecutableFile(path string, info os.FileInfo) (bool, error) {
	if !info.Mode().IsRegular() {
		return false, nil
	}
	extensions, err := programExtensions()
	if err != nil {
		return false, err
	}
	return programExtension(path, extensions), nil
}

// programExtensions returns PATHEXT, read as the UTF-16 code units that the environment holds, or "" when it is not set or empty, which
// leaves the default list. A value with a code unit without its pair is no Unicode text and an error, because no list of extensions can
// be read from it and the default list would decide in its place; os.Getenv would replace such a code unit.
func programExtensions() (string, error) {
	if value, set := os.LookupEnv("PATHEXT"); !set || value == "" {
		return "", nil
	}
	name, err := sys.UTF16PtrFromString("PATHEXT")
	if err != nil {
		return "", err
	}
	size, err := sys.GetEnvironmentVariable(name, nil, 0)
	if size == 0 {
		return "", fmt.Errorf("PATHEXT: %w", err)
	}
	value := make([]uint16, size)
	read, err := sys.GetEnvironmentVariable(name, &value[0], size)
	if read == 0 || read >= size {
		return "", fmt.Errorf("PATHEXT changed during its read: %v", err)
	}
	return programExtensionsOf(value[:read])
}

// programExtensionsOf is the text of a PATHEXT of code units, or an error for a value with a code unit without its pair.
func programExtensionsOf(value []uint16) (string, error) {
	for at := 0; at < len(value); at++ {
		switch unit := value[at]; {
		case unit >= 0xD800 && unit < 0xDC00 && at+1 < len(value) && value[at+1] >= 0xDC00 && value[at+1] < 0xE000:
			at++
		case unit >= 0xD800 && unit < 0xE000:
			return "", fmt.Errorf("PATHEXT holds no Unicode text: %s", string(utf16.Decode(value)))
		}
	}
	return string(utf16.Decode(value)), nil
}
