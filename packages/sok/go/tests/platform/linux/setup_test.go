//go:build linux

// Package linux checks the setup operations of sok that Linux decides (docs/spec/cli.md#user-path-registration,
// docs/spec/cli.md#mcp-registration): the setup record of the user PATH registration is in the user configuration folder of the
// XDG Base Directory Specification of the login shell, and a sok on a read-only volume is refused.
package linux

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
	"syscall"
	"testing"

	"golang.org/x/sys/unix"

	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// repositoryFile returns a file of the repository that holds this package, found by walking up from this source file.
func repositoryFile(t *testing.T, relative string) string {
	t.Helper()
	_, here, _, ok := runtime.Caller(0)
	if !ok {
		t.Fatal("the source file of the test is unknown")
	}
	for dir := filepath.Dir(here); ; {
		if _, err := os.Stat(filepath.Join(dir, relative)); err == nil {
			return filepath.Join(dir, relative)
		}
		if filepath.Dir(dir) == dir {
			t.Fatalf("no folder above %s holds %s", here, relative)
		}
		dir = filepath.Dir(dir)
	}
}

// copyExecutable copies the file to the path with mode 0755 and returns the canonical path of the copy.
func copyExecutable(t *testing.T, source, path string) string {
	t.Helper()
	data, err := os.ReadFile(source)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, data, 0o755); err != nil {
		t.Fatal(err)
	}
	canonical, err := filepath.EvalSymlinks(path)
	if err != nil {
		t.Fatal(err)
	}
	return canonical
}

// contract: cli.setup.user-path-registration
func TestTheSetupRecordIsInTheXdgConfigurationFolder(t *testing.T) {
	// Each case is the XDG_CONFIG_HOME of the login shell, absolute when it names a folder of the home, and the folder of the home
	// that holds the record.
	for _, test := range []struct {
		xdg      string
		set      bool
		absolute bool
		folder   string
	}{
		{"", false, false, ".config"},
		{"relative", true, false, ".config"},
		{"xdg", true, true, "xdg"},
	} {
		home, err := filepath.EvalSymlinks(t.TempDir())
		if err != nil {
			t.Fatal(err)
		}
		executable := copyExecutable(t, repositoryFile(t, "docs/spec/cases/setup/fixture.sh"),
			filepath.Join(home, "Applications", "Test.app", "Contents", "MacOS", "sok"))
		paths := "/usr/bin:/bin"
		environment := sok.AgentEnvironment{Home: &home, Path: &paths, Variables: map[string]string{}}
		if test.set {
			value := test.xdg
			if test.absolute {
				value = filepath.Join(home, value)
			}
			environment.Variables["XDG_CONFIG_HOME"] = value
		}
		if changed, err := sok.ConfigureUserPath(environment, "/bin/zsh", executable, nil); err != nil || !changed {
			t.Fatalf("XDG_CONFIG_HOME %q: changed=%v, %v", test.xdg, changed, err)
		}
		record := filepath.Join(home, test.folder, "app.soksak", "agent-setup.json")
		info, err := os.Stat(record)
		if err != nil {
			t.Fatalf("XDG_CONFIG_HOME %q: %v", test.xdg, err)
		}
		if mode := info.Mode().Perm(); mode != 0o600 {
			t.Fatalf("%s: mode %o", record, mode)
		}
		if _, err := os.Stat(filepath.Join(home, "Library")); !os.IsNotExist(err) {
			t.Fatalf("XDG_CONFIG_HOME %q: a Library folder was created: %v", test.xdg, err)
		}
	}
}

// readOnlyVolumeChild names the folder on which the child process of TestSetupRefusesASokOnAReadOnlyVolume mounts its read-only
// volume.
const readOnlyVolumeChild = "SOKSAK_READ_ONLY_VOLUME_CHILD"

// The judgement with which sok mcp install refuses the registered sok. Linux has no read-only volume on every system, so the test
// builds one: a child process of the test runs in its own user and mount namespace, mounts a tmpfs on a folder of the test, writes
// the sok, remounts the tmpfs read-only, which statfs reports as MS_RDONLY, and prints the judgement. The mount ends with the
// namespace when the child exits. The volume of the temporary folder of the test is accepted. The test needs a user namespace that
// a process without privilege may create, and the display run of the Linux test targets names each setting of the kernel that
// refuses it before the test runs (docs/spec/verification.md#user-namespaces).
// contract: cli.setup.refuses-a-read-only-volume
func TestSetupRefusesASokOnAReadOnlyVolume(t *testing.T) {
	if folder := os.Getenv(readOnlyVolumeChild); folder != "" {
		judgeOnAReadOnlyVolume(t, folder)
		return
	}
	folder := t.TempDir()
	child := exec.Command(os.Args[0], "-test.run=^TestSetupRefusesASokOnAReadOnlyVolume$")
	child.Env = append(os.Environ(), readOnlyVolumeChild+"="+folder)
	child.SysProcAttr = &syscall.SysProcAttr{
		Cloneflags:  syscall.CLONE_NEWUSER | syscall.CLONE_NEWNS,
		UidMappings: []syscall.SysProcIDMap{{ContainerID: 0, HostID: os.Getuid(), Size: 1}},
		GidMappings: []syscall.SysProcIDMap{{ContainerID: 0, HostID: os.Getgid(), Size: 1}},
	}
	output, err := child.CombinedOutput()
	want := "judgement: " + filepath.Join(folder, "sok") +
		" is on a read-only volume; move the application to a folder such as /Applications and start it again"
	if err != nil || !strings.Contains(string(output), want+"\n") {
		t.Fatalf("read-only volume: %v: %s", err, output)
	}
	writable := filepath.Join(t.TempDir(), "sok")
	if err := os.WriteFile(writable, nil, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := sok.RequireWritableVolume(writable); err != nil {
		t.Fatalf("writable volume: %v", err)
	}
}

// judgeOnAReadOnlyVolume mounts a tmpfs on the folder, writes the sok, remounts the tmpfs read-only and prints the judgement of
// the sok.
func judgeOnAReadOnlyVolume(t *testing.T, folder string) {
	if err := unix.Mount("sok", folder, "tmpfs", 0, "mode=0755"); err != nil {
		t.Fatalf("mount tmpfs on %s: %v", folder, err)
	}
	executable := filepath.Join(folder, "sok")
	if err := os.WriteFile(executable, nil, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := unix.Mount("", folder, "", unix.MS_REMOUNT|unix.MS_RDONLY, ""); err != nil {
		t.Fatalf("remount %s read-only: %v", folder, err)
	}
	err := sok.RequireWritableVolume(executable)
	if err == nil {
		t.Fatalf("%s on a read-only volume was accepted", executable)
	}
	fmt.Printf("judgement: %s\n", err)
}
