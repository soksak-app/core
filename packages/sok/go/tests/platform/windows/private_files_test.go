//go:build windows

package windows

import (
	"errors"
	"io"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"unicode"
	"unicode/utf8"

	sys "golang.org/x/sys/windows"

	"github.com/soksak-app/core/packages/sok/go/src/platform"
	_ "github.com/soksak-app/core/packages/sok/go/src/platform/windows"
)

func selectedPlatform(t *testing.T) platform.Platform {
	t.Helper()
	current, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	return current
}

// accessList is the access list of the file at path in the form of a security descriptor string, and whether it is protected from
// the entries of its folder.
func accessList(t *testing.T, path string) (string, bool) {
	t.Helper()
	descriptor, err := sys.GetNamedSecurityInfo(path, sys.SE_FILE_OBJECT, sys.DACL_SECURITY_INFORMATION)
	if err != nil {
		t.Fatalf("access list of %s: %v", path, err)
	}
	control, _, err := descriptor.Control()
	if err != nil {
		t.Fatalf("control of %s: %v", path, err)
	}
	return descriptor.String(), control&sys.SE_DACL_PROTECTED != 0
}

// requirePrivate fails unless the access list of path is protected and gives the user of the test, and nobody else, full access;
// folder tells whether the entry passes to the files and folders that are created in it.
func requirePrivate(t *testing.T, path string, folder bool) {
	t.Helper()
	user, err := sys.GetCurrentProcessToken().GetTokenUser()
	if err != nil {
		t.Fatal(err)
	}
	inherit := ""
	if folder {
		inherit = "OICI"
	}
	want := "D:P(A;" + inherit + ";FA;;;" + user.User.Sid.String() + ")"
	got, protected := accessList(t, path)
	// SetNamedSecurityInfo marks the list as one that the automatic inheritance wrote (AI), which changes no entry.
	got = strings.Replace(got, "D:PAI(", "D:P(", 1)
	if got != want || !protected {
		t.Fatalf("access list of %s is %s (protected %v), want %s", path, got, protected, want)
	}
}

// contract: log.writer.files-are-private
func TestPrepareLogDirectoryCreatesAndRestrictsDirectory(t *testing.T) {
	root := t.TempDir()
	before, _ := accessList(t, root)
	leaf := filepath.Join(root, "nested", "logs")
	if err := selectedPlatform(t).PrepareLogDirectory(leaf); err != nil {
		t.Fatal(err)
	}
	requirePrivate(t, leaf, true)
	requirePrivate(t, filepath.Dir(leaf), true)
	if after, _ := accessList(t, root); after != before {
		t.Fatalf("parent directory access list %s, want preserved %s", after, before)
	}
	shared := filepath.Join(root, "shared")
	if err := os.Mkdir(shared, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := selectedPlatform(t).PrepareLogDirectory(shared); err != nil {
		t.Fatal(err)
	}
	requirePrivate(t, shared, true)
}

// contract: platform.private.creates-new-owner-only-file, platform.private.answers-by-its-implementation
func TestCreateLogFileIsNewAndOwnerOnly(t *testing.T) {
	path := filepath.Join(t.TempDir(), "sok.jsonl")
	file, err := selectedPlatform(t).CreateLogFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
	requirePrivate(t, path, false)
	if _, err := selectedPlatform(t).CreateLogFile(path); !errors.Is(err, os.ErrExist) {
		t.Fatalf("creating the existing event-log file returned %v, want existence error", err)
	}
}

// contract: platform.private.appends-owner-only-file
func TestAppendLogFileCreatesOwnerOnlyAndPreservesExistingAccess(t *testing.T) {
	path := filepath.Join(t.TempDir(), "sok.stderr")
	for _, text := range []string{"first\n", "second\n"} {
		file, err := selectedPlatform(t).AppendLogFile(path)
		if err != nil {
			t.Fatal(err)
		}
		_, writeErr := io.WriteString(file, text)
		if err := errors.Join(writeErr, file.Close()); err != nil {
			t.Fatal(err)
		}
	}
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if string(data) != "first\nsecond\n" {
		t.Fatalf("appended file contains %q", data)
	}
	requirePrivate(t, path, false)
	shared := filepath.Join(t.TempDir(), "shared.log")
	if err := os.WriteFile(shared, nil, 0o644); err != nil {
		t.Fatal(err)
	}
	before, _ := accessList(t, shared)
	file, err := selectedPlatform(t).AppendLogFile(shared)
	if err != nil {
		t.Fatal(err)
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
	if after, _ := accessList(t, shared); after != before {
		t.Fatalf("existing appended file access list %s, want preserved %s", after, before)
	}
}

// contract: endpoint.process.lock-mode-0600
func TestOpenProcessLockFileCreatesOwnerOnlyAndPreservesExistingAccess(t *testing.T) {
	path := filepath.Join(t.TempDir(), "process.lock")
	file, err := selectedPlatform(t).OpenProcessLockFile(path)
	if err != nil {
		t.Fatal(err)
	}
	// The owner removes the lock file while it holds it open (docs/spec/endpoint.md#discovery).
	if err := os.Remove(path); err != nil {
		t.Fatalf("remove the open lock file: %v", err)
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
	file, err = selectedPlatform(t).OpenProcessLockFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
	requirePrivate(t, path, false)
	shared := filepath.Join(t.TempDir(), "existing.lock")
	if err := os.WriteFile(shared, nil, 0o644); err != nil {
		t.Fatal(err)
	}
	before, _ := accessList(t, shared)
	file, err = selectedPlatform(t).OpenProcessLockFile(shared)
	if err != nil {
		t.Fatal(err)
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
	if after, _ := accessList(t, shared); after != before {
		t.Fatalf("existing process-lock file access list %s, want preserved %s", after, before)
	}
}

// contract: platform.private.answers-by-its-implementation
func TestOpenAgentSetupLockFileIsOwnerOnlyAndRefusesASymbolicLink(t *testing.T) {
	root := t.TempDir()
	path := filepath.Join(root, "agent-setup.lock")
	file, err := selectedPlatform(t).OpenAgentSetupLockFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
	requirePrivate(t, path, false)
	link := filepath.Join(root, "link.lock")
	if err := os.Symlink(path, link); err != nil {
		t.Fatalf("create the symbolic link (the test needs the developer mode of Windows or the right to create one): %v", err)
	}
	if file, err := selectedPlatform(t).OpenAgentSetupLockFile(link); err == nil {
		file.Close()
		t.Fatal("the user setup lock opened a symbolic link")
	}
}

// A replacement file gives the user of the process alone full access, stands beside its destination with a name of its own, and
// moves over an existing destination, which then keeps that access list; a failure names the destination.
// contract: cli.output.replacement-file-is-private, platform.private.answers-by-its-implementation
func TestAReplacementFileIsPrivateAndBesideItsDestination(t *testing.T) {
	folder := t.TempDir()
	path := filepath.Join(folder, "state.json")
	if err := os.WriteFile(path, []byte("old"), 0o644); err != nil {
		t.Fatal(err)
	}
	file, err := selectedPlatform(t).CreateReplacementFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := file.Write([]byte("new")); err != nil {
		t.Fatal(err)
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
	if filepath.Dir(file.Name()) != folder || !strings.HasPrefix(filepath.Base(file.Name()), ".state.json.") {
		t.Fatalf("replacement file %s; want a new file .state.json.* in %s", file.Name(), folder)
	}
	requirePrivate(t, file.Name(), false)
	other, err := selectedPlatform(t).CreateReplacementFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if err := other.Close(); err != nil {
		t.Fatal(err)
	}
	if other.Name() == file.Name() {
		t.Fatalf("two replacement files of %s are both %s", path, file.Name())
	}
	if err := os.Remove(other.Name()); err != nil {
		t.Fatal(err)
	}
	if err := os.Rename(file.Name(), path); err != nil {
		t.Fatalf("move the replacement file over the existing destination: %v", err)
	}
	if data, err := os.ReadFile(path); err != nil || string(data) != "new" {
		t.Fatalf("replaced file holds %q, %v; want new", data, err)
	}
	requirePrivate(t, path, false)
	if entries, err := os.ReadDir(folder); err != nil || len(entries) != 1 {
		t.Fatalf("folder holds %v, %v; want only state.json", entries, err)
	}
	missing := filepath.Join(folder, "missing", "state.json")
	text := sys.ERROR_PATH_NOT_FOUND.Error()
	// The reason is the text of the system error with a lowercase first letter (contract
	// cli.file.errors-name-the-path-and-the-reason).
	first, size := utf8.DecodeRuneInString(text)
	want := missing + ": " + string(unicode.ToLower(first)) + text[size:]
	if _, err := selectedPlatform(t).CreateReplacementFile(missing); err == nil || err.Error() != want {
		t.Fatalf("CreateReplacementFile in a missing folder = %v; want %s", err, want)
	}
}

// replacement writes content into a new file beside path through the platform and answers its name.
func replacement(system platform.Platform, path, content string) (string, error) {
	file, err := system.CreateReplacementFile(path)
	if err != nil {
		return "", err
	}
	_, writeErr := file.WriteString(content)
	return file.Name(), errors.Join(writeErr, file.Close())
}

// A replacement moves the new file over a file that a shared open of another reader holds, and that open keeps reading the earlier
// content while the path names the new one (docs/spec/cli.md#operating-systems).
// contract: cli.files.replace-over-a-held-file
func TestAReplaceMovesOverAFileThatAReaderHolds(t *testing.T) {
	path := filepath.Join(t.TempDir(), "log-policy.json")
	if err := os.WriteFile(path, []byte("earlier"), 0o600); err != nil {
		t.Fatal(err)
	}
	held, err := selectedPlatform(t).OpenSharedFile(path)
	if err != nil {
		t.Fatal(err)
	}
	defer held.Close()
	name, err := replacement(selectedPlatform(t), path, "new")
	if err != nil {
		t.Fatal(err)
	}
	if err := selectedPlatform(t).ReplaceFile(name, path); err != nil {
		t.Fatalf("the replace over a held file failed: %v", err)
	}
	if read, err := io.ReadAll(held); err != nil || string(read) != "earlier" {
		t.Fatalf("the held open read %q, %v; want the earlier content", read, err)
	}
	if read, err := platform.ReadSharedFile(path); err != nil || string(read) != "new" {
		t.Fatalf("the path reads %q, %v; want the new content", read, err)
	}
}

// Shared reads of a file that another goroutine replaces again and again each read one whole content, and no replace fails
// (docs/spec/cli.md#operating-systems).
// contract: cli.files.shared-read-during-a-replace
func TestASharedReadDuringReplacesReadsOneWholeContent(t *testing.T) {
	path := filepath.Join(t.TempDir(), "workspace.json")
	contents := []string{strings.Repeat("a", 4096), strings.Repeat("b", 8192)}
	if err := os.WriteFile(path, []byte(contents[0]), 0o600); err != nil {
		t.Fatal(err)
	}
	const replaces = 200
	system := selectedPlatform(t)
	replaced := make(chan error, 1)
	go func() {
		for i := range replaces {
			name, err := replacement(system, path, contents[i%2])
			if err == nil {
				err = system.ReplaceFile(name, path)
			}
			if err != nil {
				replaced <- err
				return
			}
		}
		replaced <- nil
	}()
	for {
		read, err := platform.ReadSharedFile(path)
		if err != nil {
			t.Errorf("a read during the replaces failed: %v", err)
		} else if string(read) != contents[0] && string(read) != contents[1] {
			t.Errorf("a read during the replaces read %d bytes of no whole content", len(read))
		}
		select {
		case err := <-replaced:
			if err != nil {
				t.Fatalf("a replace during the reads failed: %v", err)
			}
			return
		default:
		}
		if t.Failed() {
			if err := <-replaced; err != nil {
				t.Errorf("a replace during the reads failed: %v", err)
			}
			return
		}
	}
}
