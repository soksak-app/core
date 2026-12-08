package platform

import (
	"fmt"
	"strings"

	sys "golang.org/x/sys/windows"
)

// PrivateFile fails unless the file at path is private to the user of the process as the host creates its private files on
// Windows: a protected access list that gives that user alone full access, the access of mode 0600 (docs/spec/cli.md#operating-systems).
func PrivateFile(path string) error {
	return privateAccess(path, "FA")
}

// PrivateDirectory fails unless the directory at path is private to the user of the process as the host creates its private
// directories on Windows: a protected access list whose one entry gives that user full access and passes to the files and
// directories in it, the access of mode 0700.
func PrivateDirectory(path string) error {
	return privateAccess(path, "OICI;FA")
}

// privateAccess fails unless the access list of path is protected and holds one entry that gives the user of the process the
// access rights, with the flags before them.
func privateAccess(path, rights string) error {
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
	flags, access, _ := strings.Cut(rights, ";")
	if access == "" {
		flags, access = "", rights
	}
	if want := "D:P(A;" + flags + ";" + access + ";;;" + user.User.Sid.String() + ")"; control&sys.SE_DACL_PROTECTED == 0 || got != want {
		return fmt.Errorf("%s has the access list %s, not %s", path, got, want)
	}
	return nil
}

// AccessOf is the access of the file at path as Windows keeps it: its access list.
func AccessOf(path string) (string, error) {
	descriptor, err := sys.GetNamedSecurityInfo(path, sys.SE_FILE_OBJECT, sys.DACL_SECURITY_INFORMATION)
	if err != nil {
		return "", fmt.Errorf("the access list of %s: %w", path, err)
	}
	return descriptor.String(), nil
}

// DirectoryOpenReason is the reason text of the system error of an open for writing of a directory, as the host names it when a
// directory stands at the path of a private file: CreateFile answers ERROR_ACCESS_DENIED, "Access is denied.".
func DirectoryOpenReason() string { return sys.ERROR_ACCESS_DENIED.Error() }

// DenyFolder takes from the user every access to the folder at path and to the files in it: a protected empty access list, which
// the files in the folder inherit as well. Windows lets every user pass a folder that it cannot search to a file in it (the
// privilege of bypass traverse checking), so a file in the folder is denied by its own access list. The owner keeps the right to
// change the access list, and the answer gives the user full access again, to the folder and to the files in it.
func DenyFolder(path string) (allow func() error, err error) {
	if err := setProtectedAccess(path, "D:P"); err != nil {
		return nil, err
	}
	return func() error {
		user, err := sys.GetCurrentProcessToken().GetTokenUser()
		if err != nil {
			return err
		}
		return setProtectedAccess(path, "D:P(A;OICI;FA;;;"+user.User.Sid.String()+")")
	}, nil
}

// setProtectedAccess sets the access list of the descriptor text on the file at path, protected from the access list of its
// folder, and passes its inheritable entries to the files in it.
func setProtectedAccess(path, descriptorText string) error {
	descriptor, err := sys.SecurityDescriptorFromString(descriptorText)
	if err != nil {
		return err
	}
	dacl, _, err := descriptor.DACL()
	if err != nil {
		return err
	}
	if err := sys.SetNamedSecurityInfo(path, sys.SE_FILE_OBJECT,
		sys.DACL_SECURITY_INFORMATION|sys.PROTECTED_DACL_SECURITY_INFORMATION, nil, nil, dacl, nil); err != nil {
		return fmt.Errorf("the access list of %s: %w", path, err)
	}
	return nil
}
