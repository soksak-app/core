//go:build linux

package linux

// The secret store of Linux through the platform: an item of the Secret Service of the session bus. The test starts a private
// session bus and gnome-keyring-daemon on it, whose login keyring the daemon creates and unlocks with a password of the test, so
// the store of the person is never read or changed. GLib reads the address of the session bus from the C environment of the
// process at its first connection, which os.Setenv does not change in a build without cgo, so the test runs the store in a child
// process of the test binary, which receives the address in its environment.

import (
	"bufio"
	"bytes"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"syscall"
	"testing"
)

// childBus is the variable that names the address of the private session bus to the child process.
const childBus = "SOKSAK_SECRET_TEST_BUS"

// startSecretService starts the private session bus and gnome-keyring-daemon, and returns the address of the bus. The cleanup of
// the test ends both processes and waits for them, and then removes the folder of their files. That folder is a new folder directly
// under the temporary folder, because the folder of t.TempDir holds the name of the test, and the address of the socket of the bus
// in it passes the 108 bytes of sun_path (unix(7)) under the temporary folder of the Go test runner.
func startSecretService(t *testing.T) string {
	folder, err := os.MkdirTemp("", "bus")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := os.RemoveAll(folder); err != nil {
			t.Error(err)
		}
	})
	configuration := filepath.Join(folder, "session.conf")
	if err := os.WriteFile(configuration, []byte(fmt.Sprintf("<busconfig><type>session</type><listen>unix:dir=%s</listen>"+
		"<policy context=\"default\"><allow send_destination=\"*\" eavesdrop=\"true\"/><allow eavesdrop=\"true\"/>"+
		"<allow own=\"*\"/></policy></busconfig>", folder)), 0o600); err != nil {
		t.Fatalf("the configuration of dbus-daemon cannot be written: %v", err)
	}
	bus := exec.Command("dbus-daemon", "--config-file="+configuration, "--nofork", "--print-address=1")
	bus.Stderr = os.Stderr
	output, err := bus.StdoutPipe()
	if err != nil {
		t.Fatal(err)
	}
	if err := bus.Start(); err != nil {
		t.Fatalf("dbus-daemon cannot start: %v", err)
	}
	t.Cleanup(func() { endProcess(t, bus, "dbus-daemon") })
	address, err := bufio.NewReader(output).ReadString('\n')
	if err != nil {
		t.Fatalf("dbus-daemon gave no address: %v", err)
	}
	address = strings.TrimSpace(address)
	data, runtime := filepath.Join(folder, "data"), filepath.Join(folder, "runtime")
	for _, each := range []string{data, runtime} {
		if err := os.Mkdir(each, 0o700); err != nil {
			t.Fatal(err)
		}
	}
	// --unlock reads the password of the login keyring from the standard input and creates the keyring when it does not exist, so
	// the login keyring is the unlocked default collection and a write asks the person for nothing.
	keyring := exec.Command("gnome-keyring-daemon", "--foreground", "--components=secrets", "--unlock")
	keyring.Env = append(os.Environ(), "XDG_DATA_HOME="+data, "XDG_RUNTIME_DIR="+runtime, "DBUS_SESSION_BUS_ADDRESS="+address)
	keyring.Stdin = strings.NewReader("check")
	keyring.Stderr = os.Stderr
	if err := keyring.Start(); err != nil {
		t.Fatalf("gnome-keyring-daemon, the Secret Service of the test, cannot start: %v", err)
	}
	t.Cleanup(func() { endProcess(t, keyring, "gnome-keyring-daemon") })
	// gdbus wait returns when the name has an owner: the bus announces the owner, so the wait follows that event.
	wait := exec.Command("gdbus", "wait", "--session", "--timeout", "60", "org.freedesktop.secrets")
	wait.Env = append(os.Environ(), "DBUS_SESSION_BUS_ADDRESS="+address)
	if output, err := wait.CombinedOutput(); err != nil {
		t.Fatalf("gnome-keyring-daemon does not own org.freedesktop.secrets: %v: %s", err, output)
	}
	return address
}

// endProcess ends a child process with SIGTERM and waits for its exit.
func endProcess(t *testing.T, command *exec.Cmd, name string) {
	if err := command.Process.Signal(syscall.SIGTERM); err != nil {
		t.Errorf("%s cannot be ended: %v", name, err)
		return
	}
	// The exit of a process that SIGTERM ended is its expected end, so only a failure of the wait itself is an error.
	if _, err := command.Process.Wait(); err != nil {
		t.Errorf("the test cannot wait for %s: %v", name, err)
	}
}

// contract: platform.linux.secret-is-an-item-of-the-secret-service
func TestSecretItemIsWrittenReadOverwrittenAndRemoved(t *testing.T) {
	if address := os.Getenv(childBus); address != "" {
		secretItemIsWrittenReadOverwrittenAndRemoved(t, address)
		return
	}
	address := startSecretService(t)
	child := exec.Command(os.Args[0], "-test.run=^TestSecretItemIsWrittenReadOverwrittenAndRemoved$", "-test.v")
	child.Env = append(os.Environ(), "DBUS_SESSION_BUS_ADDRESS="+address, childBus+"="+address)
	output, err := child.CombinedOutput()
	if err != nil {
		t.Fatalf("the store on the bus of the test failed: %v\n%s", err, output)
	}
}

func secretItemIsWrittenReadOverwrittenAndRemoved(t *testing.T, address string) {
	if bus := os.Getenv("DBUS_SESSION_BUS_ADDRESS"); bus != address {
		t.Fatalf("the child connects to %q, not to the bus of the test %q", bus, address)
	}
	service := fmt.Sprintf("app.soksak.plugin-secret.test-%d", os.Getpid())
	account := "test-plugin/token"

	if _, found, err := (implementation{}).SecretGet(service, account); err != nil || found {
		t.Fatalf("SecretGet before the write answered found %v, %v; want no item", found, err)
	}

	first := []byte{0xff, 0x00, 'a'}
	if err := (implementation{}).SecretSet(service, account, first); err != nil {
		t.Fatalf("SecretSet: %v", err)
	}
	if value, found, err := (implementation{}).SecretGet(service, account); err != nil || !found || !bytes.Equal(value, first) {
		t.Fatalf("SecretGet answered %x, found %v, %v; want %x", value, found, err, first)
	}

	if err := (implementation{}).SecretSet(service, account, []byte("second")); err != nil {
		t.Fatalf("SecretSet overwrite: %v", err)
	}
	if value, found, err := (implementation{}).SecretGet(service, account); err != nil || !found || string(value) != "second" {
		t.Fatalf("SecretGet after the overwrite answered %q, found %v, %v; want \"second\"", value, found, err)
	}

	if err := (implementation{}).SecretDelete(service, account); err != nil {
		t.Fatalf("SecretDelete: %v", err)
	}
	if _, found, err := (implementation{}).SecretGet(service, account); err != nil || found {
		t.Fatalf("SecretGet after the delete answered found %v, %v; want no item", found, err)
	}
	if err := (implementation{}).SecretDelete(service, account); err != nil {
		t.Fatalf("SecretDelete of a missing item: %v", err)
	}
}
