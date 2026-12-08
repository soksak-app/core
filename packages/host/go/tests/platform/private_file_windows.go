package platform

import (
	"fmt"
	"strings"

	sys "golang.org/x/sys/windows"
)

// PrivateFile fails unless the file at path is private to the user of the process as the host creates its private files on
// Windows: a protected access list that gives that user alone full access, the access of mode 0600 (docs/spec/cli.md#operating-systems).
func PrivateFile(path string) error {
	user, err := sys.GetCurrentProcessToken().GetTokenUser()
	if err != nil {
		return err
	}
	descriptor, err := sys.GetNamedSecurityInfo(path, sys.SE_FILE_OBJECT, sys.DACL_SECURITY_INFORMATION)
	if err != nil {
		return fmt.Errorf("the access list of %s: %w", path, err)
	}
	control, _, err := descriptor.Control()
	if err != nil {
		return fmt.Errorf("the control of the access list of %s: %w", path, err)
	}
	// SetNamedSecurityInfo marks the list as one that the automatic inheritance wrote (AI), which changes no entry.
	got := strings.Replace(descriptor.String(), "D:PAI(", "D:P(", 1)
	if want := "D:P(A;;FA;;;" + user.User.Sid.String() + ")"; control&sys.SE_DACL_PROTECTED == 0 || got != want {
		return fmt.Errorf("%s has the access list %s, not %s", path, got, want)
	}
	return nil
}
