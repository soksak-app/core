package support

// The `file:` URL of a local path, which the tests write in a registry index and in the release entries of its plugins and
// sidecars (docs/spec/installation.md#file-urls).

import (
	"fmt"
	"path/filepath"
	"strings"
)

// FileURL is file:// before the path with each separator of the system written as /, a / before a path that does not begin with
// one, such as a path on a drive letter of Windows (C:\a b names /C:/a b), and %XX for each byte that has a meaning in a URL,
// each space and control byte and each byte outside ASCII.
func FileURL(path string) string {
	slashed := filepath.ToSlash(path)
	if !strings.HasPrefix(slashed, "/") {
		slashed = "/" + slashed
	}
	var url strings.Builder
	url.WriteString("file://")
	for _, b := range []byte(slashed) {
		if b == '%' || b == '?' || b == '#' || b <= ' ' || b >= 0x7f {
			fmt.Fprintf(&url, "%%%02X", b)
		} else {
			url.WriteByte(b)
		}
	}
	return url.String()
}
