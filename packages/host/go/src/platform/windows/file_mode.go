//go:build windows

package windows

// The permission bits of a file on Windows. Windows keeps no Unix mode: the access of a file is its access list (DACL), and a
// program is a file whose extension is one of PATHEXT, the extensions that the command processor and the search of a program run.
// The bits are a view of the access list (docs/spec/hosts.md#windows-state):
//
//   - the owner bits are the rights of the entries of the owner of the file, and the bits of the group and of the others are the
//     rights of the entries of every other SID, because Windows has no group of a file that the host uses;
//   - r is FILE_READ_DATA, w is FILE_WRITE_DATA, and x is FILE_EXECUTE, which for a directory is the right to pass it and which
//     counts for a file only when its extension is a program extension;
//   - an entry that denies takes its rights away, and an entry that only passes to new files and directories is not read.
//
// A write replaces the access list with a protected list of the owner entry and, for any bit of the others, an entry of
// Everyone, so a mode of the owner alone is the private access of private_files.go; a directory passes its entries to new files
// and directories, as a private directory does. The Go host judges a program by its extension through the platform of the Go sok,
// which holds the one reading of PATHEXT of Go.

import (
	"fmt"
	"os"
	"strings"
	"unsafe"

	sys "golang.org/x/sys/windows"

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

const (
	// genericRead, genericWrite and genericExecute are GENERIC_READ, GENERIC_WRITE and GENERIC_EXECUTE as access mask bits.
	genericRead    = 0x8000_0000
	genericWrite   = 0x4000_0000
	genericExecute = 0x2000_0000
)

// maskBits is the rwx bits of an access mask, with x only where execute counts.
func maskBits(mask uint32, executeCounts bool) uint32 {
	all := mask&sys.GENERIC_ALL != 0
	var bits uint32
	if all || mask&(sys.FILE_READ_DATA|genericRead) != 0 {
		bits |= 0o4
	}
	if all || mask&(sys.FILE_WRITE_DATA|genericWrite) != 0 {
		bits |= 0o2
	}
	if executeCounts && (all || mask&(sys.FILE_EXECUTE|genericExecute) != 0) {
		bits |= 0o1
	}
	return bits
}

// modeRights is the SDDL rights of rwx bits.
func modeRights(bits uint32) string {
	if bits&0o7 == 0o7 {
		return "FA"
	}
	var rights strings.Builder
	for _, right := range []struct {
		bit  uint32
		text string
	}{{0o4, "FR"}, {0o2, "FWSD"}, {0o1, "FX"}} {
		if bits&right.bit != 0 {
			rights.WriteString(right.text)
		}
	}
	return rights.String()
}

// modeAccess is the access list in SDDL of mode for the owner SID owner; a directory passes its entries to new files and
// directories.
func modeAccess(owner string, mode uint32, directory bool) string {
	inherit := ""
	if directory {
		inherit = "OICI"
	}
	sddl := "D:P"
	for _, entry := range []struct {
		bits uint32
		sid  string
	}{{mode >> 6 & 0o7, owner}, {mode & 0o7, "WD"}} {
		if entry.bits != 0 {
			sddl += fmt.Sprintf("(A;%s;%s;;;%s)", inherit, modeRights(entry.bits), entry.sid)
		}
	}
	return sddl
}

// FileMode reads the permission bits of the file or directory at path from its access list.
func (system implementation) FileMode(path string) (uint32, error) {
	info, err := os.Stat(path)
	if err != nil {
		return 0, fmt.Errorf("file mode of %s: %w", path, err)
	}
	executeCounts := info.IsDir()
	if !executeCounts {
		if executeCounts, err = system.ExecutableFile(path, info); err != nil {
			return 0, fmt.Errorf("file mode of %s: %w", path, err)
		}
	}
	descriptor, err := sys.GetNamedSecurityInfo(path, sys.SE_FILE_OBJECT, sys.OWNER_SECURITY_INFORMATION|sys.DACL_SECURITY_INFORMATION)
	if err != nil {
		return 0, fmt.Errorf("file mode of %s: %w", path, err)
	}
	owner, _, err := descriptor.Owner()
	if err != nil {
		return 0, fmt.Errorf("file mode of %s: owner: %w", path, err)
	}
	dacl, _, err := descriptor.DACL()
	if err != nil {
		return 0, fmt.Errorf("file mode of %s: access list: %w", path, err)
	}
	// A NULL list allows every access to everyone.
	if dacl == nil {
		bits := maskBits(sys.GENERIC_ALL, executeCounts)
		return bits<<6 | bits<<3 | bits, nil
	}
	// The allowed and the denied masks of the owner and of every other SID.
	var allowed, denied [2]uint32
	for index := uint32(0); index < uint32(dacl.AceCount); index++ {
		var entry *sys.ACCESS_ALLOWED_ACE
		if err := sys.GetAce(dacl, index, &entry); err != nil {
			return 0, fmt.Errorf("file mode of %s: access entry %d: %w", path, index, err)
		}
		if entry.Header.AceFlags&sys.INHERIT_ONLY_ACE != 0 {
			continue
		}
		// An allowing and a denying entry hold the mask and the SID in the same places.
		sid := (*sys.SID)(unsafe.Pointer(&entry.SidStart))
		class := 1
		if owner != nil && sid.Equals(owner) {
			class = 0
		}
		switch entry.Header.AceType {
		case sys.ACCESS_ALLOWED_ACE_TYPE:
			allowed[class] |= uint32(entry.Mask)
		case sys.ACCESS_DENIED_ACE_TYPE:
			denied[class] |= uint32(entry.Mask)
		default:
			return 0, fmt.Errorf("file mode of %s: access entry %d of %s has the type %d, which names no permission bits", path,
				index, sid, entry.Header.AceType)
		}
	}
	bits := func(class int) uint32 {
		return maskBits(allowed[class], executeCounts) &^ maskBits(denied[class], executeCounts)
	}
	others := bits(1)
	return bits(0)<<6 | others<<3 | others, nil
}

// SetFileMode replaces the access list of the file or directory at path with the list of mode.
func (implementation) SetFileMode(path string, mode uint32) error {
	info, err := os.Stat(path)
	if err != nil {
		return fmt.Errorf("set file mode %o of %s: %w", mode, path, err)
	}
	current, err := sys.GetNamedSecurityInfo(path, sys.SE_FILE_OBJECT, sys.OWNER_SECURITY_INFORMATION)
	if err != nil {
		return fmt.Errorf("set file mode %o of %s: %w", mode, path, err)
	}
	owner, _, err := current.Owner()
	if err != nil || owner == nil {
		return fmt.Errorf("set file mode %o of %s: the owner is unknown: %v", mode, path, err)
	}
	descriptor, err := sys.SecurityDescriptorFromString(modeAccess(owner.String(), mode, info.IsDir()))
	if err != nil {
		return fmt.Errorf("set file mode %o of %s: %w", mode, path, err)
	}
	dacl, _, err := descriptor.DACL()
	if err != nil {
		return fmt.Errorf("set file mode %o of %s: access list: %w", mode, path, err)
	}
	if err := sys.SetNamedSecurityInfo(path, sys.SE_FILE_OBJECT, sys.DACL_SECURITY_INFORMATION|sys.PROTECTED_DACL_SECURITY_INFORMATION,
		nil, nil, dacl, nil); err != nil {
		return fmt.Errorf("set file mode %o of %s: %w", mode, path, err)
	}
	return nil
}
