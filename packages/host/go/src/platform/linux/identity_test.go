//go:build linux

package linux

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// identityOf returns the directory identity of path.
func identityOf(t *testing.T, path string) (string, error) {
	t.Helper()
	info, err := os.Stat(path)
	if err != nil {
		return "", err
	}
	return implementation{}.DirectoryIdentity(path, info)
}

// Two paths of one directory, the directory and a symbolic link to it, give one identity of the form DirectoryIdentityForm, and
// another directory gives another identity.
// contract: platform.linux.folder-identity-of-the-form
func TestTwoPathsOfOneDirectoryGiveOneIdentityOfTheForm(t *testing.T) {
	folder := t.TempDir()
	directory := filepath.Join(folder, "directory")
	link := filepath.Join(folder, "link")
	other := filepath.Join(folder, "other")
	for _, each := range []string{directory, other} {
		if err := os.Mkdir(each, 0o700); err != nil {
			t.Fatal(err)
		}
	}
	if err := os.Symlink(directory, link); err != nil {
		t.Fatal(err)
	}
	first, err := identityOf(t, directory)
	if err != nil {
		t.Fatal(err)
	}
	if !(implementation{}).ValidDirectoryIdentity(first) {
		t.Fatalf("identity %s does not have the form %s", first, implementation{}.DirectoryIdentityForm())
	}
	if linked, err := identityOf(t, link); err != nil || linked != first {
		t.Fatalf("link: %q, %v; the directory has %q", linked, err, first)
	}
	if another, err := identityOf(t, other); err != nil || another == first {
		t.Fatalf("other directory: %q, %v; the directory has %q", another, err, first)
	}
}

// The identity names the directory and not its path: a renamed directory keeps its identity.
// contract: platform.linux.folder-identity-survives-a-rename
func TestARenamedDirectoryKeepsItsIdentity(t *testing.T) {
	folder := t.TempDir()
	before := filepath.Join(folder, "before")
	after := filepath.Join(folder, "after")
	if err := os.Mkdir(before, 0o700); err != nil {
		t.Fatal(err)
	}
	first, err := identityOf(t, before)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.Rename(before, after); err != nil {
		t.Fatal(err)
	}
	if renamed, err := identityOf(t, after); err != nil || renamed != first {
		t.Fatalf("renamed: %q, %v; before %q", renamed, err, first)
	}
}

// A path that names no directory is an error that names the path.
// contract: platform.linux.folder-identity-of-a-missing-directory-names-it
func TestAMissingDirectoryIsAnErrorThatNamesThePath(t *testing.T) {
	folder := t.TempDir()
	info, err := os.Stat(folder)
	if err != nil {
		t.Fatal(err)
	}
	missing := filepath.Join(folder, "missing")
	_, err = implementation{}.DirectoryIdentity(missing, info)
	if err == nil || !strings.Contains(err.Error(), missing) {
		t.Fatalf("error %v does not name %s", err, missing)
	}
}

// ValidDirectoryIdentity accepts the form of DirectoryIdentityForm only: the uppercase hyphenated UUID, the decimal handle type
// and the uppercase hexadecimal handle bytes.
// contract: platform.linux.folder-identity-form-is-validated
func TestValidDirectoryIdentityAcceptsOnlyTheForm(t *testing.T) {
	if !(implementation{}).ValidDirectoryIdentity("023155B9-0D03-44E5-8B1B-C8083752D10D:1:21E00800E45DB835") {
		t.Fatal("the form is refused")
	}
	for _, identity := range []string{
		"",
		"2049:1234",
		"023155B9-0D03-44E5-8B1B-C8083752D10D:1234",
		"023155b9-0d03-44e5-8b1b-c8083752d10d:1:21E00800E45DB835",
		"023155B9-0D03-44E5-8B1B-C8083752D10D:1:21e00800e45db835",
		"023155B9-0D03-44E5-8B1B-C8083752D10D:1:21E00800E45DB83",
		"023155B9-0D03-44E5-8B1B-C8083752D10D:1:",
		"023155B9-0D03-44E5-8B1B-C8083752D10D::21E00800E45DB835",
		"023155B9-0D03-44E5-8B1B-C8083752D10D:-1:21E00800E45DB835",
		"023155B90D0344E58B1BC8083752D10D:1:21E00800E45DB835",
	} {
		if (implementation{}).ValidDirectoryIdentity(identity) {
			t.Errorf("%q is accepted", identity)
		}
	}
	if !(implementation{}).ValidDirectoryIdentity("023155B9-0D03-44E5-8B1B-C8083752D10D:1:" + strings.Repeat("AB", 128)) {
		t.Error("a handle of 128 bytes is refused")
	}
	if (implementation{}).ValidDirectoryIdentity("023155B9-0D03-44E5-8B1B-C8083752D10D:1:" + strings.Repeat("AB", 129)) {
		t.Error("a handle of 129 bytes is accepted")
	}
}
