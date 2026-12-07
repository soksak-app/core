//go:build windows

package windows

import (
	"net"
	"os"
	"os/exec"
	"testing"
)

// startReader starts a shell that runs until its standard input closes, and answers the close of its input.
func startReader(t *testing.T) (*exec.Cmd, func()) {
	t.Helper()
	service := exec.Command(os.Getenv("ComSpec"), "/c", "pause")
	input, err := service.StdinPipe()
	if err != nil {
		t.Fatal(err)
	}
	if err := service.Start(); err != nil {
		t.Fatal(err)
	}
	return service, func() {
		if err := input.Close(); err != nil {
			t.Errorf("close the input of the service: %v", err)
		}
	}
}

// contract: platform.windows.persistent.service-pipe-connects
func TestTheConnectionToAServicePipeCarriesLines(t *testing.T) {
	// The listener of the endpoint stands in for a service: a service listens on a pipe of the same form.
	listener, endpoint, err := implementation{}.Listen(t.TempDir(), "test-service")
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	accepted := make(chan net.Conn, 1)
	go func() {
		conn, err := listener.Accept()
		if err != nil {
			t.Error(err)
		}
		accepted <- conn
	}()
	client, err := implementation{}.ConnectService(endpoint.Address)
	if err != nil {
		t.Fatal(err)
	}
	defer client.Close()
	service := <-accepted
	if service == nil {
		t.FailNow()
	}
	defer service.Close()
	if _, err := client.Write([]byte("hello\n")); err != nil {
		t.Fatal(err)
	}
	buffer := make([]byte, 16)
	n, err := service.Read(buffer)
	if err != nil || string(buffer[:n]) != "hello\n" {
		t.Fatalf("the service read %q, %v", buffer[:n], err)
	}
	if _, err := service.Write([]byte("ok\n")); err != nil {
		t.Fatal(err)
	}
	n, file, err := implementation{}.ReceiveService(client, buffer)
	if err != nil || file != nil || string(buffer[:n]) != "ok\n" {
		t.Fatalf("the host received %q, %v, %v", buffer[:n], file, err)
	}
	if _, err := (implementation{}).ConnectService(`\\.\pipe\soksak-service-missing-0`); err == nil {
		t.Fatal("a connection to a pipe that does not exist succeeded")
	}
}

type waitAnswer struct {
	ended bool
	err   error
}

// The wait for a service process answers its end (docs/spec/persistent-services.md#updates).
// contract: platform.windows.persistent.service-process-wait-answers-its-end
func TestTheWaitForAServiceProcessAnswersItsEnd(t *testing.T) {
	service, end := startReader(t)
	answer := make(chan waitAnswer, 1)
	go func() {
		ended, err := (implementation{}).WaitServiceProcessEnd(service.Process.Pid, make(chan struct{}))
		answer <- waitAnswer{ended, err}
	}()
	end()
	if got := <-answer; !got.ended || got.err != nil {
		t.Errorf("wait: %v, %v, want true", got.ended, got.err)
	}
	if err := service.Wait(); err != nil {
		t.Fatal(err)
	}
}

// A process that does not exist has ended.
// contract: platform.windows.persistent.service-process-wait-answers-its-end
func TestAServiceProcessThatDoesNotExistHasEnded(t *testing.T) {
	service := exec.Command(os.Getenv("ComSpec"), "/c", "exit 0")
	if err := service.Run(); err != nil {
		t.Fatal(err)
	}
	for _, pid := range []int{service.Process.Pid, 0} {
		if ended, err := (implementation{}).WaitServiceProcessEnd(pid, make(chan struct{})); !ended || err != nil {
			t.Errorf("%d: %v, %v, want true", pid, ended, err)
		}
	}
}

// The stop ends the wait for a service process that runs, which answers that the process did not end; a stopped signal answers
// so at once.
// contract: platform.windows.persistent.service-process-wait-answers-its-end
func TestTheStopEndsTheWaitForAServiceProcess(t *testing.T) {
	service, end := startReader(t)
	stop := make(chan struct{})
	answer := make(chan waitAnswer, 1)
	go func() {
		ended, err := (implementation{}).WaitServiceProcessEnd(service.Process.Pid, stop)
		answer <- waitAnswer{ended, err}
	}()
	close(stop)
	if got := <-answer; got.ended || got.err != nil {
		t.Errorf("stop during the wait: %v, %v, want false", got.ended, got.err)
	}
	if ended, err := (implementation{}).WaitServiceProcessEnd(service.Process.Pid, stop); ended || err != nil {
		t.Errorf("stopped signal: %v, %v, want false", ended, err)
	}
	end()
	if err := service.Wait(); err != nil {
		t.Fatal(err)
	}
}
