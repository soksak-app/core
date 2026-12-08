package workbench

import "strings"

// The paths of folders that the host gives and that the workbench builds on: a chosen folder, a saved path, the root of a project
// and the folder of the account homes. The host writes them with the path interface of its own system, and the workbench, which
// cannot name that system, keeps the form of each value (docs/spec/hosts.md#absolute-paths): a path in the POSIX form, which starts
// with / or ~/, joins and splits at /, and a path in the Windows form, which starts with a drive letter or \\, joins with the
// separator that it holds and splits at either separator. path/filepath builds the form of the system that runs the workbench, which
// turns /chosen into \chosen on Windows and leaves C:\chosen whole on macOS.

// posixFolder tells whether path is in the POSIX form: it starts with / or ~/.
func posixFolder(path string) bool {
	return strings.HasPrefix(path, "/") || strings.HasPrefix(path, "~/")
}

// folderSeparators are the separators at which path splits: / in the POSIX form, \ and / in the Windows form.
func folderSeparators(path string) string {
	if posixFolder(path) {
		return "/"
	}
	return `\/`
}

// joinFolder is the path of the element name inside the folder: the folder without its trailing separators, the separator of its
// form, and name. A Windows folder joins with \ unless it holds / and no \, as C:/Projects does.
func joinFolder(folder, name string) string {
	separator := "/"
	if !posixFolder(folder) && (strings.Contains(folder, `\`) || !strings.Contains(folder, "/")) {
		separator = `\`
	}
	return strings.TrimRight(folder, folderSeparators(folder)) + separator + name
}

// splitFolder is the folder that holds path and the last element of path, after the trailing separators of path. The folder of an
// element of the root keeps the root: / for /work, C:\ for C:\work, \\server\share\ for \\server\share\work. A path without a
// separator has the folder "".
func splitFolder(path string) (folder, name string) {
	separators := folderSeparators(path)
	trimmed := strings.TrimRight(path, separators)
	if trimmed == "" || (len(trimmed) == 2 && trimmed[1] == ':') {
		// A root, / or C:\, is in no folder.
		return path, ""
	}
	at := strings.LastIndexAny(trimmed, separators)
	if at < 0 {
		return "", trimmed
	}
	folder, name = trimmed[:at], trimmed[at+1:]
	switch {
	case folder == "" || (len(folder) == 2 && folder[1] == ':') || folder == "~":
		// The root keeps its separator: /, C:\ and ~/.
		folder = trimmed[:at+1]
	case !posixFolder(path) && strings.HasPrefix(folder, `\\`) && strings.Count(strings.Trim(folder, `\/`), `\`)+strings.Count(strings.Trim(folder, `\/`), "/") < 2:
		// \\server\share is the root of a share, which keeps its separator as C:\ does.
		folder = trimmed[:at+1]
	}
	return folder, name
}

// lastElement is the last element of a folder path in its form: the name of the project whose root it is.
func lastElement(path string) string {
	// silent: the last element names the project; the folder above it is not part of the name.
	if _, name := splitFolder(path); name != "" {
		return name
	}
	// The root itself, / or C:\, names its project with its own path.
	return path
}
