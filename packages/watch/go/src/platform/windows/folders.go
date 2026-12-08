//go:build windows

package windows

import (
	"errors"
	"os"
	"path/filepath"
	"syscall"
)

// Folders reads path with FindFirstFile and FindNextFile, which open the folder with FILE_SHARE_DELETE, as std::fs::read_dir of
// Rust does. os.ReadDir opens the folder without FILE_SHARE_DELETE, so a removal of the folder by the process that the watcher
// serves, or by another process, failed with ERROR_SHARING_VIOLATION while the watcher read it. A reparse point, such as a
// symbolic link or a junction, is no folder, as for filepath.WalkDir.
func (implementation) Folders(path string) ([]string, error) {
	pattern, err := syscall.UTF16PtrFromString(filepath.Join(path, "*"))
	if err != nil {
		return nil, &os.PathError{Op: "FindFirstFile", Path: path, Err: err}
	}
	var data syscall.Win32finddata
	handle, err := syscall.FindFirstFile(pattern, &data)
	if err != nil {
		return nil, &os.PathError{Op: "FindFirstFile", Path: path, Err: err}
	}
	var names []string
	for {
		name := syscall.UTF16ToString(data.FileName[:])
		folder := data.FileAttributes&syscall.FILE_ATTRIBUTE_DIRECTORY != 0 && data.FileAttributes&syscall.FILE_ATTRIBUTE_REPARSE_POINT == 0
		if folder && name != "." && name != ".." {
			names = append(names, name)
		}
		if err := syscall.FindNextFile(handle, &data); err != nil {
			if errors.Is(err, syscall.ERROR_NO_MORE_FILES) {
				break
			}
			return nil, errors.Join(&os.PathError{Op: "FindNextFile", Path: path, Err: err}, findClose(handle, path))
		}
	}
	if err := findClose(handle, path); err != nil {
		return nil, err
	}
	return names, nil
}

func findClose(handle syscall.Handle, path string) error {
	if err := syscall.FindClose(handle); err != nil {
		return &os.PathError{Op: "FindClose", Path: path, Err: err}
	}
	return nil
}
