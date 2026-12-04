//go:build linux

package linux

// The login shell of the user is the pw_shell member of the user database entry of the user id (getpwuid_r of pwd.h). The
// module runs without cgo, and neither os/user, which has no shell member and reads only /etc/passwd without cgo, nor
// golang.org/x/sys/unix reads that member through the name service of the C library, so getpwuid_r of the C library, which the
// native library links, is called through purego.

import (
	"fmt"
	"os"
	"structs"
	"syscall"
	"unicode/utf8"
)

// passwd is struct passwd of pwd.h of the GNU C library.
type passwd struct {
	_              structs.HostLayout
	name, password *byte
	uid, gid       uint32
	gecos, dir     *byte
	shell          *byte
}

var getpwuidR func(uid uint32, entry *passwd, buffer *byte, size uintptr, result **passwd) int32

func init() { bind("getpwuid_r", &getpwuidR) }

// LoginShell returns pw_shell of the user database entry of the user of this process.
func (implementation) LoginShell() (string, error) {
	if err := ensureNative(); err != nil {
		return "", fmt.Errorf("login shell: %w", err)
	}
	uid := uint32(os.Getuid())
	for size := 1024; ; size *= 2 {
		var entry passwd
		var result *passwd
		buffer := make([]byte, size)
		code := getpwuidR(uid, &entry, &buffer[0], uintptr(size), &result)
		if syscall.Errno(code) == syscall.ERANGE && size < 1<<20 {
			continue
		}
		if code != 0 {
			return "", fmt.Errorf("getpwuid_r for uid %d: errno %d", uid, code)
		}
		if result == nil {
			return "", fmt.Errorf("the user database has no entry for uid %d", uid)
		}
		shell := goString(entry.shell)
		if shell == "" {
			return "", fmt.Errorf("the user database names no login shell for uid %d", uid)
		}
		if !utf8.ValidString(shell) {
			return "", fmt.Errorf("the login shell of uid %d is not valid UTF-8", uid)
		}
		return shell, nil
	}
}

// LogonEnvironment answers that the system holds no environment of a logon apart from the login shell, whose start files set it.
func (implementation) LogonEnvironment() ([]string, bool, error) { return nil, false, nil }
