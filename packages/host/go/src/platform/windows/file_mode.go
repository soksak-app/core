//go:build windows

package windows

// The program files of Windows. Windows keeps no execute bit: a program is a file whose extension is one of PATHEXT, the
// extensions that the command processor and the search of a program run. os.FileMode carries no access list, so the Go host judges
// a program by its extension alone, through the platform of the Go sok, which holds the one reading of PATHEXT of Go; the Rust host
// reads the permission bits from the access list (file_mode.rs).

import (
	"os"
	"strings"

	sokplatform "github.com/soksak-app/core/packages/sok/go/src/platform"
	// The Windows platform of the Go sok registers itself with the platform package when it is imported.
	_ "github.com/soksak-app/core/packages/sok/go/src/platform/windows"
)

// ExecutableFile reports whether the file is a regular file whose extension is a program extension of PATHEXT, or the error of a PATHEXT
// that is no Unicode text.
func (implementation) ExecutableFile(path string, info os.FileInfo) (bool, error) {
	system, err := sokplatform.Current()
	if err != nil {
		return false, err
	}
	return system.ExecutableFile(path, info)
}

// ProgramFileNames are the names of the program name that the command processor searches, through the platform of the Go sok.
func (implementation) ProgramFileNames(name string) ([]string, error) {
	system, err := sokplatform.Current()
	if err != nil {
		return nil, err
	}
	return system.ProgramFileNames(name)
}

// PathVariable is PATH in any letter case: the names of an environment of Windows are not case sensitive.
func (implementation) PathVariable(name string) bool { return strings.EqualFold(name, "PATH") }
