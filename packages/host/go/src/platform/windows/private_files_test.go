//go:build windows

package windows

import (
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"strings"
	"testing"

	sys "golang.org/x/sys/windows"
)

// accessOf is the owner and the access list of the file or directory at path in SDDL.
func accessOf(t *testing.T, path string) string {
	t.Helper()
	descriptor, err := sys.GetNamedSecurityInfo(path, sys.SE_FILE_OBJECT, sys.OWNER_SECURITY_INFORMATION|sys.DACL_SECURITY_INFORMATION)
	if err != nil {
		t.Fatalf("%s: %v", path, err)
	}
	return descriptor.String()
}

// userSID is the SID of the user of the test process in SDDL.
func userSID(t *testing.T) string {
	t.Helper()
	user, err := sys.GetCurrentProcessToken().GetTokenUser()
	if err != nil {
		t.Fatal(err)
	}
	return user.User.Sid.String()
}

// privateDirectorySDDL is the owner and the access list of a new private directory: the current user owns it, and the one entry of
// the protected list allows the current user all access and passes to the files and directories in it.
func privateDirectorySDDL(t *testing.T) string {
	user := userSID(t)
	return fmt.Sprintf("O:%[1]sD:P(A;OICI;FA;;;%[1]s)", user)
}

// privateFileSDDL is the owner and the access list of a new private file.
func privateFileSDDL(t *testing.T) string {
	user := userSID(t)
	return fmt.Sprintf("O:%[1]sD:P(A;;FA;;;%[1]s)", user)
}

// shareWithEveryone replaces the access list of path with an unprotected list that also allows everyone to read, as a file that
// another program made.
func shareWithEveryone(t *testing.T, path string) string {
	t.Helper()
	descriptor, err := sys.SecurityDescriptorFromString(fmt.Sprintf("D:(A;;FA;;;%s)(A;;FR;;;WD)", userSID(t)))
	if err != nil {
		t.Fatal(err)
	}
	dacl, _, err := descriptor.DACL()
	if err != nil {
		t.Fatal(err)
	}
	if err := sys.SetNamedSecurityInfo(path, sys.SE_FILE_OBJECT, sys.DACL_SECURITY_INFORMATION|sys.UNPROTECTED_DACL_SECURITY_INFORMATION, nil, nil, dacl, nil); err != nil {
		t.Fatal(err)
	}
	return accessOf(t, path)
}

// contract: platform.windows.private.protected-list-of-the-current-user
func TestNewPrivateDirectoriesHaveTheProtectedListOfTheCurrentUser(t *testing.T) {
	root := t.TempDir()
	existing := shareWithEveryone(t, root)
	middle := filepath.Join(root, "middle")
	leaf := filepath.Join(middle, "leaf")
	if err := (implementation{}).CreatePrivateDirectories(leaf); err != nil {
		t.Fatalf("create private directories: %v", err)
	}
	for _, path := range []string{middle, leaf} {
		if access := accessOf(t, path); access != privateDirectorySDDL(t) {
			t.Fatalf("%s has %s, want %s", path, access, privateDirectorySDDL(t))
		}
	}
	if err := (implementation{}).CreatePrivateDirectories(root); err != nil {
		t.Fatalf("create an existing directory: %v", err)
	}
	if access := accessOf(t, root); access != existing {
		t.Fatalf("the existing directory has %s, want %s", access, existing)
	}
	file := filepath.Join(root, "file")
	if err := os.WriteFile(file, nil, 0o600); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).CreatePrivateDirectories(filepath.Join(file, "below")); err == nil {
		t.Fatal("a directory below a file was created")
	}
}

// contract: platform.windows.private.protected-list-of-the-current-user
func TestNewPrivateFilesHaveTheProtectedListOfTheCurrentUser(t *testing.T) {
	directory := t.TempDir()
	system := implementation{}

	created := filepath.Join(directory, "process.lock")
	file, err := system.CreatePrivateFile(created)
	if err != nil {
		t.Fatalf("create private file: %v", err)
	}
	if _, err := io.WriteString(file, "owner"); err != nil {
		t.Fatal(err)
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
	if access := accessOf(t, created); access != privateFileSDDL(t) {
		t.Fatalf("new file has %s, want %s", access, privateFileSDDL(t))
	}
	if _, err := system.CreatePrivateFile(created); !errors.Is(err, os.ErrExist) {
		t.Fatalf("creating an existing file returned %v, want an existence error", err)
	}

	opened, err := system.OpenPrivateFile(created)
	if err != nil {
		t.Fatalf("open private file: %v", err)
	}
	contents, err := io.ReadAll(opened)
	if err != nil {
		t.Fatal(err)
	}
	if string(contents) != "owner" {
		t.Fatalf("the opened file holds %q", contents)
	}
	if _, err := io.WriteString(opened, "+"); err != nil {
		t.Fatalf("the opened file is not writable: %v", err)
	}
	if err := opened.Close(); err != nil {
		t.Fatal(err)
	}
	if _, err := system.OpenPrivateFile(filepath.Join(directory, "missing")); !errors.Is(err, os.ErrNotExist) {
		t.Fatalf("opening a missing file returned %v, want a missing error", err)
	}

	appended := filepath.Join(directory, "private.log")
	for _, line := range []string{"first\n", "second\n"} {
		file, err := system.AppendPrivateFile(appended)
		if err != nil {
			t.Fatalf("append private file: %v", err)
		}
		_, writeErr := io.WriteString(file, line)
		if err := errors.Join(writeErr, file.Close()); err != nil {
			t.Fatal(err)
		}
	}
	if data, err := os.ReadFile(appended); err != nil || string(data) != "first\nsecond\n" {
		t.Fatalf("appended file holds %q, %v", data, err)
	}
	if access := accessOf(t, appended); access != privateFileSDDL(t) {
		t.Fatalf("new appended file has %s, want %s", access, privateFileSDDL(t))
	}

	written := filepath.Join(directory, "private.json")
	for _, contents := range []string{"first contents\n", "second\n"} {
		if err := system.WritePrivateFile(written, []byte(contents)); err != nil {
			t.Fatalf("write private file: %v", err)
		}
	}
	if data, err := os.ReadFile(written); err != nil || string(data) != "second\n" {
		t.Fatalf("written file holds %q, %v", data, err)
	}
	if access := accessOf(t, written); access != privateFileSDDL(t) {
		t.Fatalf("new written file has %s, want %s", access, privateFileSDDL(t))
	}
}

// contract: platform.windows.private.existing-file-keeps-its-access
func TestExistingFilesKeepTheirAccess(t *testing.T) {
	directory := t.TempDir()
	system := implementation{}
	for name, open := range map[string]func(string) error{
		"append": func(path string) error {
			file, err := system.AppendPrivateFile(path)
			if err != nil {
				return err
			}
			_, writeErr := io.WriteString(file, "+")
			return errors.Join(writeErr, file.Close())
		},
		"write": func(path string) error { return system.WritePrivateFile(path, []byte("+")) },
		"open": func(path string) error {
			file, err := system.OpenPrivateFile(path)
			if err != nil {
				return err
			}
			return file.Close()
		},
	} {
		path := filepath.Join(directory, name)
		if err := os.WriteFile(path, []byte("shared"), 0o644); err != nil {
			t.Fatal(err)
		}
		existing := shareWithEveryone(t, path)
		if err := open(path); err != nil {
			t.Fatalf("%s an existing file: %v", name, err)
		}
		if access := accessOf(t, path); access != existing {
			t.Fatalf("%s: the existing file has %s, want %s", name, access, existing)
		}
	}
}

// contract: platform.windows.private.existing-file-keeps-its-access
func TestAnOpenPrivateFileCanBeReadAndRemovedByOtherOpens(t *testing.T) {
	path := filepath.Join(t.TempDir(), "process.lock")
	file, err := (implementation{}).CreatePrivateFile(path)
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	if _, err := io.WriteString(file, "owner"); err != nil {
		t.Fatal(err)
	}
	if data, err := os.ReadFile(path); err != nil || string(data) != "owner" {
		t.Fatalf("another open read %q, %v", data, err)
	}
	if err := os.Remove(path); err != nil {
		t.Fatalf("the open file cannot be removed: %v", err)
	}
}

// contract: platform.windows.private.reader-refuses-another-user
func TestPrivateDirectoryChecksTheKindTheOwnerAndTheAccess(t *testing.T) {
	root := t.TempDir()
	system := implementation{}

	created := filepath.Join(root, "parent", "recordings")
	if err := system.PrivateDirectory(created); err != nil {
		t.Fatalf("private directory: %v", err)
	}
	for _, path := range []string{filepath.Dir(created), created} {
		if access := accessOf(t, path); access != privateDirectorySDDL(t) {
			t.Fatalf("%s has %s, want %s", path, access, privateDirectorySDDL(t))
		}
	}
	if err := system.PrivateDirectory(created); err != nil {
		t.Fatalf("an existing private directory is refused: %v", err)
	}

	file := filepath.Join(root, "file")
	if err := os.WriteFile(file, nil, 0o600); err != nil {
		t.Fatal(err)
	}
	if err := system.PrivateDirectory(file); err == nil || err.Error() != file+" is not a directory" {
		t.Fatalf("a file returned %v", err)
	}

	shared := filepath.Join(root, "shared")
	if err := os.Mkdir(shared, 0o700); err != nil {
		t.Fatal(err)
	}
	shareWithEveryone(t, shared)
	if err := system.PrivateDirectory(shared); err == nil || err.Error() != shared+" grants access to S-1-1-0, want the current user alone" {
		t.Fatalf("a shared directory returned %v", err)
	}
}

// contract: platform.windows.private.reader-refuses-another-user
func TestTheAccessCheckRefusesAnotherOwnerAndAnotherUser(t *testing.T) {
	user, err := sys.GetCurrentProcessToken().GetTokenUser()
	if err != nil {
		t.Fatal(err)
	}
	sid := user.User.Sid.String()
	for _, check := range []struct {
		sddl string
		want string
	}{
		{fmt.Sprintf("O:%[1]sD:P(A;OICI;FA;;;%[1]s)", sid), ""},
		{fmt.Sprintf("O:%[1]sD:P(D;;FW;;;WD)(A;;FA;;;%[1]s)", sid), ""},
		{fmt.Sprintf("O:SYD:P(A;;FA;;;%s)", sid), "folder belongs to another user"},
		{fmt.Sprintf("O:%[1]sD:P(A;;FA;;;%[1]s)(A;;FR;;;BA)", sid), "folder grants access to S-1-5-32-544, want the current user alone"},
		{fmt.Sprintf("O:%sD:NO_ACCESS_CONTROL", sid), "folder grants access to everyone, want the current user alone"},
	} {
		descriptor, err := sys.SecurityDescriptorFromString(check.sddl)
		if err != nil {
			t.Fatal(err)
		}
		err = checkPrivateAccess("folder", descriptor, user.User.Sid)
		if check.want == "" && err != nil || check.want != "" && (err == nil || err.Error() != check.want) {
			t.Fatalf("%s returned %v, want %q", check.sddl, err, check.want)
		}
	}
}

// contract: platform.windows.private.protected-list-of-the-current-user
func TestSecureServiceDirectoryLeavesTheCurrentUserAlone(t *testing.T) {
	directory := filepath.Join(t.TempDir(), "service")
	if err := os.Mkdir(directory, 0o755); err != nil {
		t.Fatal(err)
	}
	shareWithEveryone(t, directory)
	if err := (implementation{}).SecureServiceDirectory(directory); err != nil {
		t.Fatalf("secure service directory: %v", err)
	}
	// SetNamedSecurityInfo marks the list as passed on to the contents (AI); the owner stays as it was.
	access := accessOf(t, directory)
	if want := fmt.Sprintf("D:PAI(A;OICI;FA;;;%s)", userSID(t)); !strings.HasSuffix(access, want) {
		t.Fatalf("the service directory has %s, want the access list %s", access, want)
	}
	if err := (implementation{}).SecureServiceDirectory(filepath.Join(directory, "missing")); err == nil {
		t.Fatal("a missing directory was secured")
	}
}

// contract: platform.windows.private.protected-list-of-the-current-user
func TestIsNamedFileFollowsThePath(t *testing.T) {
	directory := t.TempDir()
	path := filepath.Join(directory, "process.lock")
	file, err := (implementation{}).CreatePrivateFile(path)
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	if named, err := (implementation{}).IsNamedFile(file, path); err != nil || !named {
		t.Fatalf("the file is not named by its path: %v, %v", named, err)
	}
	if err := os.Remove(path); err != nil {
		t.Fatal(err)
	}
	if named, err := (implementation{}).IsNamedFile(file, path); err != nil || named {
		t.Fatalf("a removed path names the file: %v, %v", named, err)
	}
	if err := os.WriteFile(path, nil, 0o600); err != nil {
		t.Fatal(err)
	}
	if named, err := (implementation{}).IsNamedFile(file, path); err != nil || named {
		t.Fatalf("a replaced path names the file: %v, %v", named, err)
	}
}

// contract: platform.windows.lock.one-byte-beyond-the-content
func TestTheFileLockExcludesOtherOpensAndLeavesTheContentReadable(t *testing.T) {
	path := filepath.Join(t.TempDir(), "process.lock")
	system := implementation{}
	owner, err := system.CreatePrivateFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if locked, err := system.TryLockFile(owner); err != nil || !locked {
		t.Fatalf("the first lock: %v, %v", locked, err)
	}
	if _, err := io.WriteString(owner, `{"pid":1,"boot":"b"}`); err != nil {
		t.Fatalf("the owner cannot write under its lock: %v", err)
	}
	starter, err := system.OpenPrivateFile(path)
	if err != nil {
		t.Fatal(err)
	}
	defer starter.Close()
	if locked, err := system.TryLockFile(starter); err != nil || locked {
		t.Fatalf("a second open took the held lock: %v, %v", locked, err)
	}
	if data, err := os.ReadFile(path); err != nil || string(data) != `{"pid":1,"boot":"b"}` {
		t.Fatalf("the content of a held lock reads %q, %v", data, err)
	}
	if err := owner.Close(); err != nil {
		t.Fatal(err)
	}
	if locked, err := system.TryLockFile(starter); err != nil || !locked {
		t.Fatalf("the lock was not released at the close: %v, %v", locked, err)
	}
	closed, err := os.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	if err := closed.Close(); err != nil {
		t.Fatal(err)
	}
	if _, err := system.TryLockFile(closed); err == nil || !strings.HasPrefix(err.Error(), path+": ") {
		t.Fatalf("a closed file returned %v", err)
	}
}

// contract: sidecars.environment.windows-writes-no-sok-link
func TestTheSokLinkWritesNothingOnWindows(t *testing.T) {
	configuration := t.TempDir()
	if err := (implementation{}).LinkSok(filepath.Join(configuration, "sok"), filepath.Join(configuration, "bundle", "sok")); err != nil {
		t.Fatalf("the sok link failed: %v", err)
	}
	entries, err := os.ReadDir(configuration)
	if err != nil {
		t.Fatal(err)
	}
	if len(entries) != 0 {
		t.Fatalf("the sok link left %v in the configuration directory", entries)
	}
}

// The index of a file is its file index in its volume, which a hard link of the file shares, and a new file at the path has another.
// contract: diagnostics.crash.file-index-is-the-number-of-the-file
func TestTheIndexOfAFileIsItsFileIndex(t *testing.T) {
	path := filepath.Join(t.TempDir(), "report")
	if err := os.WriteFile(path, []byte("one"), 0o600); err != nil {
		t.Fatal(err)
	}
	// A second name keeps the file of the first in use, so the file written after the removal gets another index.
	kept := filepath.Join(t.TempDir(), "kept")
	if err := os.Link(path, kept); err != nil {
		t.Fatal(err)
	}
	index := func(path string) uint64 {
		t.Helper()
		info, err := os.Stat(path)
		if err != nil {
			t.Fatal(err)
		}
		index, err := implementation{}.FileIndex(path, info)
		if err != nil {
			t.Fatal(err)
		}
		return index
	}
	first := index(path)
	if link := index(kept); link != first {
		t.Fatalf("the index of %s is %d, want the index %d of its other name %s", kept, link, first, path)
	}
	if err := os.Remove(path); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, []byte("two"), 0o600); err != nil {
		t.Fatal(err)
	}
	if second := index(path); second == first {
		t.Fatalf("a new file at %s has the index %d of the removed one", path, first)
	}
}
