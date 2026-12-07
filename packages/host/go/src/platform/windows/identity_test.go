//go:build windows

package windows

import (
	"os"
	"path/filepath"
	"testing"
)

// Two paths of one directory, the directory and a path through its parent, give one identity of the form, and another directory
// gives another identity.
// contract: platform.windows.identity.names-the-directory
func TestTwoPathsOfOneDirectoryGiveOneIdentityOfTheForm(t *testing.T) {
	folder := t.TempDir()
	directory := filepath.Join(folder, "directory")
	other := filepath.Join(folder, "other")
	for _, path := range []string{directory, other} {
		if err := os.Mkdir(path, 0o700); err != nil {
			t.Fatal(err)
		}
	}
	first, err := (implementation{}).DirectoryIdentity(directory, nil)
	if err != nil {
		t.Fatal(err)
	}
	if !(implementation{}).ValidDirectoryIdentity(first) {
		t.Fatalf("identity %s does not have the form %s", first, (implementation{}).DirectoryIdentityForm())
	}
	// filepath.Join would clean the path, so the path through the parent is joined by hand.
	throughParent := directory + `\..\directory`
	if got, err := (implementation{}).DirectoryIdentity(throughParent, nil); err != nil || got != first {
		t.Fatalf("the path through the parent gave %q, %v, want %q", got, err, first)
	}
	if got, err := (implementation{}).DirectoryIdentity(other, nil); err != nil || got == first {
		t.Fatalf("the other directory gave %q, %v, want another identity than %q", got, err, first)
	}
}

// The identity names the directory and not its path: a renamed directory keeps its identity.
// contract: platform.windows.identity.names-the-directory
func TestARenamedDirectoryKeepsItsIdentity(t *testing.T) {
	folder := t.TempDir()
	before := filepath.Join(folder, "before")
	after := filepath.Join(folder, "after")
	if err := os.Mkdir(before, 0o700); err != nil {
		t.Fatal(err)
	}
	first, err := (implementation{}).DirectoryIdentity(before, nil)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.Rename(before, after); err != nil {
		t.Fatal(err)
	}
	if got, err := (implementation{}).DirectoryIdentity(after, nil); err != nil || got != first {
		t.Fatalf("the renamed directory gave %q, %v, want %q", got, err, first)
	}
}

// A path that names no directory is an error.
// contract: platform.windows.identity.missing-directory-is-an-error
func TestAMissingDirectoryIsAnError(t *testing.T) {
	missing := filepath.Join(t.TempDir(), "missing")
	if got, err := (implementation{}).DirectoryIdentity(missing, nil); err == nil {
		t.Fatalf("%s has the identity %q", missing, got)
	}
}

// The valid form is a decimal volume serial number, a colon and a decimal file index only.
// contract: platform.windows.identity.form-is-the-volume-and-the-file-index
func TestTheValidIdentityIsTheVolumeAndTheFileIndexOnly(t *testing.T) {
	if !(implementation{}).ValidDirectoryIdentity("2864434397:1125899906842669") {
		t.Fatal("the form of the volume and the file index is refused")
	}
	for _, identity := range []string{"", "2864434397", "2864434397:", ":1125899906842669", "2864434397:-1",
		"AABBCCDD:1125899906842669", "2864434397:1:2", " 2864434397:1"} {
		if (implementation{}).ValidDirectoryIdentity(identity) {
			t.Errorf("%q is accepted", identity)
		}
	}
}
