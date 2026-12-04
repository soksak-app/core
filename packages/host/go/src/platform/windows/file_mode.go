//go:build windows

package windows

// The program files of Windows. Windows keeps no execute bit: a program is a file whose extension is one of PATHEXT, the
// extensions that the command processor and the search of a program run. os.FileMode carries no access list, so the Go host judges
// a program by its extension alone; the Rust host reads the permission bits from the access list (file_mode.rs).

import (
	"os"
	"path/filepath"
	"strings"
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

// ExecutableFile reports whether the file is a regular file whose extension is a program extension of PATHEXT.
func (implementation) ExecutableFile(path string, info os.FileInfo) bool {
	return info.Mode().IsRegular() && programExtension(path, os.Getenv("PATHEXT"))
}
