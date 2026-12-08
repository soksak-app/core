package support

import "testing"

// UnreadableFolder makes the folder at path one that the user of the test process can neither read nor search, nor remove with
// what it holds (platform.System.MakeUnreadable), until the returned function or the end of the test gives the access back.
func UnreadableFolder(t testing.TB, path string) (restore func()) {
	t.Helper()
	return restrictedFolder(t, path, system().MakeUnreadable)
}

// UnwritableFolder makes the folder at path one in which the user of the test process can create no file or folder
// (platform.System.MakeUnwritable), until the returned function or the end of the test gives the access back.
func UnwritableFolder(t testing.TB, path string) (restore func()) {
	t.Helper()
	return restrictedFolder(t, path, system().MakeUnwritable)
}

// DeniedReason is the error of the system for an access that the permissions of a file refuse (platform.System.DeniedReason).
func DeniedReason() error { return system().DeniedReason() }

// restrictedFolder applies restrict to the folder at path and returns the function that gives the access back once; the end of
// the test gives it back when the test did not.
func restrictedFolder(t testing.TB, path string, restrict func(string) error) func() {
	t.Helper()
	if err := restrict(path); err != nil {
		t.Fatal(err)
	}
	restored := false
	restore := func() {
		t.Helper()
		if restored {
			return
		}
		restored = true
		if err := system().MakeAccessible(path); err != nil {
			t.Error(err)
		}
	}
	t.Cleanup(restore)
	return restore
}
