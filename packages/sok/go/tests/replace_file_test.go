package tests

// Checks the file replacement of the platform on each system: a replacement moves over a file that a reader holds, and shared
// reads during replacements each read one whole content (docs/spec/cli.md#operating-systems).

import (
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"strings"
	"testing"

	sok "github.com/soksak-app/core/packages/sok/go/src"
	"github.com/soksak-app/core/packages/sok/go/src/platform"
	_ "github.com/soksak-app/core/packages/sok/go/src/platform/darwin"
	_ "github.com/soksak-app/core/packages/sok/go/src/platform/linux"
	_ "github.com/soksak-app/core/packages/sok/go/src/platform/windows"
)

// currentPlatform answers the platform of this system.
func currentPlatform(t *testing.T) platform.Platform {
	t.Helper()
	current, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	return current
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
	held, err := currentPlatform(t).OpenSharedFile(path)
	if err != nil {
		t.Fatal(err)
	}
	defer held.Close()
	name, err := replacement(currentPlatform(t), path, "new")
	if err != nil {
		t.Fatal(err)
	}
	if err := currentPlatform(t).ReplaceFile(name, path); err != nil {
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
	system := currentPlatform(t)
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

// A command line reads endpoint.json while the host replaces it, as the host publishes the endpoint at its start: each read of the
// endpoint during replacements reads one whole endpoint, and no replace fails, because the read shares the deletion of the file
// (docs/spec/cli.md#operating-systems).
// contract: cli.files.shared-read-during-a-replace
func TestAnEndpointReadDuringReplacesReadsOneWholeEndpoint(t *testing.T) {
	folder := t.TempDir()
	path := filepath.Join(folder, "endpoint.json")
	system := currentPlatform(t)
	transport, _ := system.EndpointTransport()
	contents := make([]string, 2)
	for i, address := range []string{"first", "second"} {
		contents[i] = fmt.Sprintf(`{"transport":%q,"address":%q,"pid":%d}`, transport, address, os.Getpid())
	}
	if err := os.WriteFile(path, []byte(contents[0]), 0o600); err != nil {
		t.Fatal(err)
	}
	const replaces = 200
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
		endpoint, err := sok.ReadEndpoint(folder)
		if err != nil {
			t.Errorf("a read of the endpoint during the replaces failed: %v", err)
		} else if endpoint.Address != "first" && endpoint.Address != "second" {
			t.Errorf("a read of the endpoint during the replaces read the address %q", endpoint.Address)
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
