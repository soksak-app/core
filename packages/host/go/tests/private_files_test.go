// Tests of the platform operations for files and directories exclusive to the current user (docs/spec/hosts.md#platform-interface).
package host_test

import (
	"errors"
	"io"
	"os"
	"path/filepath"
	"testing"

	platform "github.com/soksak-app/core/packages/host/go/src/platform"
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
)

func currentPlatform(t *testing.T) platform.Platform {
	t.Helper()
	current, err := platform.Current()
	if err != nil {
		t.Fatalf("platform failed: %v", err)
	}
	return current
}

// accessOf is the access of the file at path as the system keeps it, so a test sees that an operation left it unchanged.
func accessOf(t *testing.T, path string) string {
	t.Helper()
	access, err := testplatform.AccessOf(path)
	if err != nil {
		t.Fatal(err)
	}
	return access
}

// contract: platform.private.creates-owner-only-directories
func TestCreatePrivateDirectoriesMakesMissingDirectoriesOwnerOnly(t *testing.T) {
	root := t.TempDir()
	if err := os.Chmod(root, 0o755); err != nil {
		t.Fatal(err)
	}
	middle := filepath.Join(root, "middle")
	leaf := filepath.Join(middle, "leaf")
	if err := currentPlatform(t).CreatePrivateDirectories(leaf); err != nil {
		t.Fatalf("create private directories: %v", err)
	}
	for _, path := range []string{middle, leaf} {
		if err := testplatform.PrivateDirectory(path); err != nil {
			t.Fatal(err)
		}
	}
	// The permissions of a directory that already exists are not changed.
	before := accessOf(t, root)
	if err := currentPlatform(t).CreatePrivateDirectories(root); err != nil {
		t.Fatalf("create an existing directory: %v", err)
	}
	if after := accessOf(t, root); after != before {
		t.Fatalf("existing directory has the access %s, want %s", after, before)
	}
}

// contract: platform.private.appends-owner-only-file
func TestAppendPrivateFileCreatesAnOwnerOnlyFileAndAppends(t *testing.T) {
	path := filepath.Join(t.TempDir(), "private.log")
	for _, line := range []string{"first\n", "second\n"} {
		file, err := currentPlatform(t).AppendPrivateFile(path)
		if err != nil {
			t.Fatalf("append private file: %v", err)
		}
		_, writeErr := io.WriteString(file, line)
		if err := errors.Join(writeErr, file.Close()); err != nil {
			t.Fatal(err)
		}
	}
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if string(data) != "first\nsecond\n" {
		t.Fatalf("file holds %q", data)
	}
	if err := testplatform.PrivateFile(path); err != nil {
		t.Fatalf("new file: %v", err)
	}
	// The permissions of a file that already exists are not changed.
	shared := filepath.Join(t.TempDir(), "shared.log")
	if err := os.WriteFile(shared, nil, 0o644); err != nil {
		t.Fatal(err)
	}
	before := accessOf(t, shared)
	file, err := currentPlatform(t).AppendPrivateFile(shared)
	if err != nil {
		t.Fatalf("append an existing file: %v", err)
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
	if after := accessOf(t, shared); after != before {
		t.Fatalf("existing file has the access %s, want %s", after, before)
	}
}

// contract: platform.private.creates-new-owner-only-file
func TestCreatePrivateFileCreatesANewOwnerOnlyFileOnly(t *testing.T) {
	path := filepath.Join(t.TempDir(), "private.lock")
	file, err := currentPlatform(t).CreatePrivateFile(path)
	if err != nil {
		t.Fatalf("create private file: %v", err)
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
	if err := testplatform.PrivateFile(path); err != nil {
		t.Fatalf("new file: %v", err)
	}
	if _, err := currentPlatform(t).CreatePrivateFile(path); !errors.Is(err, os.ErrExist) {
		t.Fatalf("creating an existing file returned %v, want an existence error", err)
	}
}

// contract: platform.private.writes-owner-only-file
func TestWritePrivateFileCreatesAnOwnerOnlyFileAndReplacesItsContents(t *testing.T) {
	path := filepath.Join(t.TempDir(), "private.json")
	for _, contents := range []string{"first contents\n", "second\n"} {
		if err := currentPlatform(t).WritePrivateFile(path, []byte(contents)); err != nil {
			t.Fatalf("write private file: %v", err)
		}
	}
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if string(data) != "second\n" {
		t.Fatalf("file holds %q", data)
	}
	if err := testplatform.PrivateFile(path); err != nil {
		t.Fatalf("new file: %v", err)
	}
	// The permissions of a file that already exists are not changed.
	shared := filepath.Join(t.TempDir(), "shared.json")
	if err := os.WriteFile(shared, nil, 0o644); err != nil {
		t.Fatal(err)
	}
	before := accessOf(t, shared)
	if err := currentPlatform(t).WritePrivateFile(shared, []byte("x")); err != nil {
		t.Fatalf("write an existing file: %v", err)
	}
	if after := accessOf(t, shared); after != before {
		t.Fatalf("existing file has the access %s, want %s", after, before)
	}
}
