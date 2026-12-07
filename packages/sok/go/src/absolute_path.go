package sok

import "strings"

// IsAbsolutePath reports whether path is the absolute path of a folder of an operating system by the one text rule of plugin-api
// (isAbsolutePath of packages/plugin-api/absolute-path.js, docs/spec/hosts.md#absolute-paths). A host writes such a path with the path
// interface of its own system, and the readers of the page apply the rule without knowing that system, so the rule accepts the
// absolute form of each system that a host runs on: a POSIX path that starts with /, and a Windows path that starts with a drive
// letter, a colon and a separator, or with \\ and a name (a UNC share or the \\?\ prefix). The forms that name no absolute folder on
// either system are refused: // (implementation-defined on POSIX), /<letter>: (the path of a file URL with a drive letter), a drive
// letter without a separator (relative to the current folder of that drive letter), a single \ at the start (relative to the drive
// letter of the current folder), and a NUL byte. filepath.IsAbs judges the form of its own system only, so it refuses /a on Windows.
func IsAbsolutePath(path string) bool {
	if strings.Contains(path, "\x00") {
		return false
	}
	letter := func(c byte) bool { return (c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') }
	separator := func(c byte) bool { return c == '\\' || c == '/' }
	if strings.HasPrefix(path, "/") {
		driveURL := len(path) >= 3 && letter(path[1]) && path[2] == ':'
		return !strings.HasPrefix(path, "//") && !driveURL
	}
	drive := len(path) >= 3 && letter(path[0]) && path[1] == ':' && separator(path[2])
	share := len(path) >= 3 && path[0] == '\\' && path[1] == '\\' && !separator(path[2])
	return drive || share
}
