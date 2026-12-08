//go:build windows

package windows

import (
	"fmt"
	"os"
	"regexp"

	sys "golang.org/x/sys/windows"
)

// directoryIdentityPattern is the form that DirectoryIdentity returns: the decimal volume serial number, a colon and the decimal file index.
var directoryIdentityPattern = regexp.MustCompile(`^[0-9]+:[0-9]+$`)

// DirectoryIdentityForm names the form that DirectoryIdentity returns.
func (implementation) DirectoryIdentityForm() string {
	return "<volume serial number>:<file index>"
}

// ValidDirectoryIdentity reports whether identity has the form that DirectoryIdentity returns.
func (implementation) ValidDirectoryIdentity(identity string) bool {
	return directoryIdentityPattern.MatchString(identity)
}

// DirectoryIdentity identifies a directory by the volume serial number and the file index.
func (implementation) DirectoryIdentity(path string, _ os.FileInfo) (string, error) {
	info, err := fileInformation(path)
	if err != nil {
		return "", err
	}
	return fmt.Sprintf("%d:%d", info.VolumeSerialNumber, fileIndex(info)), nil
}

// fileInformation reads the record of GetFileInformationByHandle for the file or directory at path. The open asks for no access and
// shares the file with every other open, and backup semantics open a directory as well.
func fileInformation(path string) (sys.ByHandleFileInformation, error) {
	var info sys.ByHandleFileInformation
	name, err := sys.UTF16PtrFromString(path)
	if err != nil {
		return info, err
	}
	handle, err := sys.CreateFile(name, 0, sys.FILE_SHARE_READ|sys.FILE_SHARE_WRITE|sys.FILE_SHARE_DELETE, nil, sys.OPEN_EXISTING, sys.FILE_FLAG_BACKUP_SEMANTICS, 0)
	if err != nil {
		return info, err
	}
	defer sys.CloseHandle(handle)
	err = sys.GetFileInformationByHandle(handle, &info)
	return info, err
}

// fileIndex is the number of the file in its volume: nFileIndexHigh shifted left by 32 bits and joined with nFileIndexLow.
func fileIndex(info sys.ByHandleFileInformation) uint64 {
	return uint64(info.FileIndexHigh)<<32 | uint64(info.FileIndexLow)
}
