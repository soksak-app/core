package host_test

import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log"
	"net"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"slices"
	"strconv"
	"strings"
	"sync"
	"testing"
	"time"

	host "github.com/soksak-app/core/packages/host/go/src"
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
	sok "github.com/soksak-app/core/packages/sok/go/src"
)

type SidecarMessage = host.SidecarMessage
type SidecarDeclaration = host.SidecarDeclaration

var NewSidecars = host.NewSidecars

func writeHarnessEndpoint(t *testing.T, directory, socket string) {
	t.Helper()
	service := filepath.Join(directory, "services", "service")
	if err := os.MkdirAll(service, 0o700); err != nil {
		t.Fatal(err)
	}
	endpoint, err := json.Marshal(map[string]any{
		"protocol": 1, "pid": os.Getpid(), "socket": socket, "token": "harness-token",
	})
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(service, "endpoint.json"), endpoint, 0o600); err != nil {
		t.Fatal(err)
	}
}

// serveHarnessConnections accepts connections connections. For each connection, it returns the requests after authentication, and a connection that returned the open request is
// cut to reproduce a connection loss while running. The connection to cut is chosen by the request and not by the order received:
// a connection that one host connected again can arrive before the first connection of another host. It replies to close-owner with a failure.
func serveHarnessConnections(t *testing.T, listener net.Listener, connections int) <-chan error {
	t.Helper()
	done := make(chan error, 1)
	go func() {
		var wg sync.WaitGroup
		var mu sync.Mutex
		var firstErr error
		fail := func(err error) {
			mu.Lock()
			defer mu.Unlock()
			if firstErr == nil {
				firstErr = err
			}
		}
		for index := 0; index < connections; index++ {
			connection, err := listener.Accept()
			if err != nil {
				fail(err)
				break
			}
			wg.Add(1)
			go func() {
				defer wg.Done()
				defer connection.Close()
				reader := bufio.NewReader(connection)
				line, err := reader.ReadBytes('\n')
				if err != nil {
					fail(err)
					return
				}
				var hello map[string]any
				if err := json.Unmarshal(line, &hello); err != nil || hello["operation"] != "hello" || hello["protocol"] != float64(1) || hello["token"] != "harness-token" {
					_, _ = io.WriteString(connection, `{"operation":"hello","ok":false,"error":"authentication failed"}`+"\n")
					return
				}
				_, _ = io.WriteString(connection, `{"operation":"hello","protocol":1,"ok":true}`+"\n")
				for {
					line, err = reader.ReadBytes('\n')
					if err != nil {
						return
					}
					var request map[string]any
					if json.Unmarshal(line, &request) != nil {
						return
					}
					if request["operation"] == "close-owner" {
						requestID, _ := request["request"].(string)
						response, _ := json.Marshal(map[string]any{"operation": "closed-owner", "request": requestID, "ok": false, "error": "close failed"})
						_, _ = connection.Write(append(response, '\n'))
						return
					}
					_, _ = connection.Write(line)
					// The operation of a page request is inside the body. A reconnection uses the endpoint and
					// must keep the identity that the host declared.
					if body, ok := request["body"].(map[string]any); ok && body["operation"] == "open" {
						return
					}
				}
			}()
		}
		wg.Wait()
		mu.Lock()
		defer mu.Unlock()
		done <- firstErr
	}()
	return done
}

// contract: sidecars-transport.endpoint.concurrent-hosts-share-authenticated-service, sidecars-transport.hello.declares-protocol-one, sidecars-transport.reconnect.after-connection-loss-preserves-owner
func TestPersistentTransportHarnessEndpointAuthConcurrentReconnectAndCloseAck(t *testing.T) {
	// Two hosts open at the same time. The order in which a connection that one host connected again after a loss is made before the first connection of another host
	// is also checked. The service must cut the first connection of each host regardless of that order.
	t.Run("concurrent", func(t *testing.T) { runHarnessReconnect(t, false) })
	t.Run("second opens after the first reconnected", func(t *testing.T) { runHarnessReconnect(t, true) })
}

func runHarnessReconnect(t *testing.T, sequential bool) {
	root := t.TempDir()
	socketDirectory := support.SocketParent(t)
	socket := filepath.Join(socketDirectory, "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	writeHarnessEndpoint(t, root, socket)
	serverDone := serveHarnessConnections(t, listener, 4)

	first, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	second, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	firstOwner := support.NewSidecarRecorder(t, "/first")
	secondOwner := support.NewSidecarRecorder(t, "/second")

	awaitInitial := func(owner *support.SidecarRecorder) {
		owner.Next(t)
	}
	// The host connects the cut socket again immediately and sends the connection event. A send after
	// it receives that event goes to the connection made again, so endpoint reuse and reconnection are verified.
	awaitConnection := func(owner *support.SidecarRecorder) {
		if event := owner.Next(t); string(event.Body) != `{"connected":true,"event":"connection"}` {
			t.Fatalf("event after the connection loss = %s, want the connection event", event.Body)
		}
	}
	if sequential {
		// The second host makes its first connection after the first host was cut and the service received the connection made again.
		if err := firstOwner.Send(first, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
			t.Fatal(err)
		}
		awaitInitial(firstOwner)
		awaitConnection(firstOwner)
		if err := secondOwner.Send(second, "fixture-service", "surface-2", json.RawMessage(`{"operation":"open"}`)); err != nil {
			t.Fatal(err)
		}
		awaitInitial(secondOwner)
		awaitConnection(secondOwner)
	} else {
		start := make(chan struct{})
		var group sync.WaitGroup
		for _, send := range []func() error{
			func() error {
				<-start
				return firstOwner.Send(first, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`))
			},
			func() error {
				<-start
				return secondOwner.Send(second, "fixture-service", "surface-2", json.RawMessage(`{"operation":"open"}`))
			},
		} {
			group.Add(1)
			go func(send func() error) {
				defer group.Done()
				if err := send(); err != nil {
					t.Error(err)
				}
			}(send)
		}
		close(start)
		group.Wait()
		for _, owner := range []*support.SidecarRecorder{firstOwner, secondOwner} {
			awaitInitial(owner)
		}
		for _, owner := range []*support.SidecarRecorder{firstOwner, secondOwner} {
			awaitConnection(owner)
		}
	}
	if err := firstOwner.Send(first, "fixture-service", "surface-1", json.RawMessage(`{"operation":"reconnect"}`)); err != nil {
		t.Fatal(err)
	}
	if err := secondOwner.Send(second, "fixture-service", "surface-2", json.RawMessage(`{"operation":"reconnect"}`)); err != nil {
		t.Fatal(err)
	}
	for _, owner := range []*support.SidecarRecorder{firstOwner, secondOwner} {
		if event := owner.Next(t); string(event.Body) != `{"operation":"reconnect"}` {
			t.Fatalf("reconnect event = %s", event.Body)
		}
	}

	// The stop ends the connections and sends no close-owner (docs/spec/persistent-services.md#service-transport).
	first.Stop()
	second.Stop()
	if err := <-serverDone; err != nil {
		t.Fatal(err)
	}
}

// contract: sidecars-transport.stop.own-close-is-not-a-read-error
func TestPersistentStopDoesNotLogItsOwnCloseAsAReadError(t *testing.T) {
	root := t.TempDir()
	socketDirectory := support.SocketParent(t)
	socket := filepath.Join(socketDirectory, "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	writeHarnessEndpoint(t, root, socket)
	var written strings.Builder
	var mu sync.Mutex
	log.SetOutput(writerFunc(func(p []byte) (int, error) {
		mu.Lock()
		defer mu.Unlock()
		return written.Write(p)
	}))
	t.Cleanup(func() { log.SetOutput(os.Stderr) })

	// The service does not close the connection even after it replied to shutdown. The host closes the connection.
	release := make(chan struct{})
	served := make(chan error, 1)
	go func() {
		connection, err := listener.Accept()
		if err != nil {
			served <- err
			return
		}
		defer connection.Close()
		reader := bufio.NewReader(connection)
		for {
			line, err := reader.ReadBytes('\n')
			if err != nil {
				served <- nil
				<-release
				return
			}
			var request map[string]any
			if err := json.Unmarshal(line, &request); err != nil {
				served <- err
				return
			}
			operation, _ := request["operation"].(string)
			var reply map[string]any
			switch operation {
			case "hello":
				reply = map[string]any{"operation": "hello", "protocol": 1, "ok": true}
			case "close-owner":
				reply = map[string]any{"operation": "closed-owner", "request": request["request"], "ok": true}
			case "shutdown":
				reply = map[string]any{"operation": "shutdown", "request": request["request"], "ok": true}
			}
			if reply != nil {
				encoded, _ := json.Marshal(reply)
				if _, err := connection.Write(append(encoded, '\n')); err != nil {
					served <- err
					return
				}
			}
		}
	}()

	sidecars, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/stop")
	if err := owner.Send(sidecars, "fixture-service", "surface", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	sidecars.Stop()
	if err := <-served; err != nil {
		t.Fatal(err)
	}
	close(release)
	mu.Lock()
	defer mu.Unlock()
	if strings.Contains(written.String(), "persistent read") {
		t.Fatalf("the stop logged its own close of the connection: %q", written.String())
	}
}

// contract: sidecars-transport.hello.rejects-auth-failure
func TestPersistentTransportHarnessAuthFailure(t *testing.T) {
	root := t.TempDir()
	socketDirectory := support.SocketParent(t)
	socket := filepath.Join(socketDirectory, "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	writeHarnessEndpoint(t, root, socket)
	go func() {
		connection, err := listener.Accept()
		if err != nil {
			return
		}
		defer connection.Close()
		_, _ = bufio.NewReader(connection).ReadBytes('\n')
		_, _ = io.WriteString(connection, `{"operation":"hello","ok":false,"error":"authentication or protocol mismatch"}`+"\n")
	}()
	sidecars, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/auth")
	err = owner.Send(sidecars, "fixture-service", "surface", json.RawMessage(`{"operation":"open"}`))
	if err == nil || !strings.Contains(err.Error(), "authentication handshake failed") {
		t.Fatalf("auth error = %v", err)
	}
}

// contract: sidecars-transport.hello.rejects-unsupported-protocol-without-replacing-endpoint
func TestPersistentTransportRejectsUnsupportedHelloProtocolWithoutReplacingEndpoint(t *testing.T) {
	root := t.TempDir()
	socketDirectory := support.SocketParent(t)
	socket := filepath.Join(socketDirectory, "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	writeHarnessEndpoint(t, root, socket)
	endpointPath := filepath.Join(root, "services", "service", "endpoint.json")
	endpointBefore, err := os.ReadFile(endpointPath)
	if err != nil {
		t.Fatal(err)
	}
	serverDone := make(chan error, 1)
	go func() {
		connection, acceptErr := listener.Accept()
		if acceptErr != nil {
			serverDone <- acceptErr
			return
		}
		defer connection.Close()
		if _, readErr := bufio.NewReader(connection).ReadBytes('\n'); readErr != nil {
			serverDone <- readErr
			return
		}
		_, writeErr := io.WriteString(connection, `{"operation":"hello","protocol":2,"ok":true}`+"\n")
		serverDone <- writeErr
	}()

	sidecars, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/protocol")
	err = owner.Send(sidecars, "fixture-service", "surface", json.RawMessage(`{"operation":"open"}`))
	if err == nil || !strings.Contains(err.Error(), "protocol mismatch in hello response") {
		t.Fatalf("protocol mismatch error = %v", err)
	}
	endpointAfter, err := os.ReadFile(endpointPath)
	if err != nil {
		t.Fatal(err)
	}
	if string(endpointAfter) != string(endpointBefore) {
		t.Fatalf("endpoint was replaced after protocol mismatch: before=%s after=%s", endpointBefore, endpointAfter)
	}
	if err := <-serverDone; err != nil {
		t.Fatal(err)
	}
}

// contract: sidecars-transport.endpoint.replaces-dead-service-endpoint
func TestPersistentTransportReplacesEndpointLeftByDeadService(t *testing.T) {
	executableDir := t.TempDir()
	configDir := t.TempDir()
	serviceDir := filepath.Join(configDir, "services", "service")
	if err := os.MkdirAll(serviceDir, 0o700); err != nil {
		t.Fatal(err)
	}
	socketDir := support.SocketParent(t)
	socket := filepath.Join(socketDir, "service.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	stale := exec.Command("/usr/bin/true")
	if err := stale.Start(); err != nil {
		t.Fatal(err)
	}
	stalePID := stale.Process.Pid
	if err := stale.Wait(); err != nil {
		t.Fatal(err)
	}
	writeHarnessEndpoint(t, configDir, socket)
	staleEndpoint := map[string]any{
		"protocol": 1, "pid": stalePID, "socket": socket, "token": "stale-token",
	}
	encoded, err := json.Marshal(staleEndpoint)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(serviceDir, "endpoint.json"), encoded, 0o600); err != nil {
		t.Fatal(err)
	}

	replacement := map[string]any{
		"protocol": 1, "pid": 1, "socket": socket, "token": "replacement-token",
	}
	replacementJSON, err := json.Marshal(replacement)
	if err != nil {
		t.Fatal(err)
	}
	support.Fixture(t, executableDir, "service", "write "+string(replacementJSON)+"\nexit 0\n")

	serverDone := make(chan error, 1)
	go func() {
		connection, err := listener.Accept()
		if err != nil {
			serverDone <- err
			return
		}
		defer connection.Close()
		reader := bufio.NewReader(connection)
		line, err := reader.ReadBytes('\n')
		if err != nil {
			serverDone <- err
			return
		}
		var hello map[string]any
		if err := json.Unmarshal(line, &hello); err != nil || hello["token"] != "replacement-token" {
			serverDone <- fmt.Errorf("unexpected replacement hello: %s", line)
			return
		}
		if _, err := io.WriteString(connection, `{"operation":"hello","protocol":1,"ok":true}`+"\n"); err != nil {
			serverDone <- err
			return
		}
		line, err = reader.ReadBytes('\n')
		if err != nil {
			serverDone <- err
			return
		}
		if _, err := connection.Write(line); err != nil {
			serverDone <- err
			return
		}
		// The stop ends the connection and sends no close-owner (docs/spec/persistent-services.md#service-transport).
		if line, err := reader.ReadBytes('\n'); err != io.EOF {
			serverDone <- fmt.Errorf("the stop sent %q (%v) instead of ending the connection", line, err)
			return
		}
		serverDone <- nil
	}()

	sidecars, err := NewSidecars(support.HarnessDeclarations(executableDir), configDir)
	if err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/replacement")
	if err := owner.Send(sidecars, "fixture-service", "surface", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	event := owner.Next(t)
	if event.Surface != "surface" {
		t.Fatalf("unexpected surface: %s", event.Surface)
	}
	if _, err := os.Stat(filepath.Join(serviceDir, "endpoint.json")); !os.IsNotExist(err) {
		t.Fatalf("stale endpoint was not removed: %v", err)
	}
	sidecars.Stop()
	if err := <-serverDone; err != nil {
		t.Fatal(err)
	}
}

// replacesTheEndpointOfAnotherProcess writes an endpoint whose modification time is published and whose pid is pid, a live process
// that is not the publisher, with a socket that does not exist, and checks that a send removes it and connects to the service
// that the creation path starts (docs/spec/persistent-services.md#endpoint-publisher).
func replacesTheEndpointOfAnotherProcess(t *testing.T, pid int, published time.Time) {
	t.Helper()
	executableDir := t.TempDir()
	configDir := t.TempDir()
	serviceDir := filepath.Join(configDir, "services", "service")
	socketDir := support.SocketParent(t)
	socket := filepath.Join(socketDir, "service.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	writeHarnessEndpoint(t, configDir, socket)
	endpointPath := filepath.Join(serviceDir, "endpoint.json")
	stale, err := json.Marshal(map[string]any{
		"protocol": 1, "pid": pid, "socket": filepath.Join(socketDir, "missing.sock"), "token": "stale-token",
	})
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(endpointPath, stale, 0o600); err != nil {
		t.Fatal(err)
	}
	if err := os.Chtimes(endpointPath, published, published); err != nil {
		t.Fatal(err)
	}

	replacement, err := json.Marshal(map[string]any{
		"protocol": 1, "pid": 1, "socket": socket, "token": "replacement-token",
	})
	if err != nil {
		t.Fatal(err)
	}
	support.Fixture(t, executableDir, "service", "write "+string(replacement)+"\nexit 0\n")

	serverDone := make(chan error, 1)
	go func() {
		connection, err := listener.Accept()
		if err != nil {
			serverDone <- err
			return
		}
		defer connection.Close()
		reader := bufio.NewReader(connection)
		line, err := reader.ReadBytes('\n')
		if err != nil {
			serverDone <- err
			return
		}
		var hello map[string]any
		if err := json.Unmarshal(line, &hello); err != nil || hello["token"] != "replacement-token" {
			serverDone <- fmt.Errorf("unexpected replacement hello: %s", line)
			return
		}
		if _, err := io.WriteString(connection, `{"operation":"hello","protocol":1,"ok":true}`+"\n"); err != nil {
			serverDone <- err
			return
		}
		if line, err = reader.ReadBytes('\n'); err != nil {
			serverDone <- err
			return
		}
		if _, err := connection.Write(line); err != nil {
			serverDone <- err
			return
		}
		// The stop ends the connection and sends no close-owner (docs/spec/persistent-services.md#service-transport).
		if line, err := reader.ReadBytes('\n'); err != io.EOF {
			serverDone <- fmt.Errorf("the stop sent %q (%v) instead of ending the connection", line, err)
			return
		}
		serverDone <- nil
	}()

	sidecars, err := NewSidecars(support.HarnessDeclarations(executableDir), configDir)
	if err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/stale")
	if err := owner.Send(sidecars, "fixture-service", "surface", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatalf("the endpoint of pid %d, which did not publish it, was not replaced: %v", pid, err)
	}
	if event := owner.Next(t); event.Surface != "surface" {
		t.Fatalf("unexpected surface: %s", event.Surface)
	}
	if _, err := os.Stat(endpointPath); !os.IsNotExist(err) {
		t.Fatalf("the stale endpoint was not removed: %v", err)
	}
	sidecars.Stop()
	if err := <-serverDone; err != nil {
		t.Fatal(err)
	}
}

// An endpoint whose pid names a live process that started after the endpoint was published is stale, as the endpoint of a
// machine restart is when its pid belongs to another program: the host removes it and starts the service.
// contract: sidecars-transport.endpoint.replaces-the-endpoint-of-a-reused-pid
func TestPersistentTransportReplacesTheEndpointOfAReusedPID(t *testing.T) {
	// The process that holds the pid of the endpoint starts after the publication time, which the modification time of the
	// endpoint states. It reads its input, whose write end the check holds, so it runs until the check ends it. The publication
	// precedes the start by a second, more than the clock tick in which Linux records a start time
	// (docs/spec/persistent-services.md#endpoint-publisher).
	published := time.Now().Add(-time.Second)
	other := exec.Command("cat")
	if _, err := other.StdinPipe(); err != nil {
		t.Fatal(err)
	}
	if err := other.Start(); err != nil {
		t.Fatal(err)
	}
	defer func() { other.Process.Kill(); other.Wait() }()
	replacesTheEndpointOfAnotherProcess(t, other.Process.Pid, published)
}

// An endpoint whose pid names a live process of another user is stale, although that process started before the publication:
// the service runs as the user of the host. A check that root does not run uses process 1, the first process of the system,
// which root runs; a check that root runs starts a process of the user nobody (65534).
// contract: sidecars-transport.endpoint.foreign-process-is-not-the-publisher
func TestPersistentTransportReplacesTheEndpointOfAProcessOfAnotherUser(t *testing.T) {
	if os.Geteuid() != 0 {
		replacesTheEndpointOfAnotherProcess(t, 1, time.Now())
		return
	}
	other := exec.Command("sleep", "30")
	if err := testplatform.RunAsNobody(other); err != nil {
		t.Fatal(err)
	}
	if err := other.Start(); err != nil {
		t.Fatal(err)
	}
	defer func() { other.Process.Kill(); other.Wait() }()
	replacesTheEndpointOfAnotherProcess(t, other.Process.Pid, time.Now().Add(time.Minute))
}

// contract: sidecars-transport.endpoint.live-unreachable-reported-without-replacement
func TestPersistentTransportReportsLiveButUnreachableEndpointWithoutReplacement(t *testing.T) {
	root := t.TempDir()
	socketDir := support.SocketParent(t)
	missingSocket := filepath.Join(socketDir, "missing.sock")
	serviceDir := filepath.Join(root, "services", "service")
	if err := os.MkdirAll(serviceDir, 0o700); err != nil {
		t.Fatal(err)
	}
	endpointPath := filepath.Join(serviceDir, "endpoint.json")
	endpoint := map[string]any{
		"protocol": 1, "pid": os.Getpid(), "socket": missingSocket, "token": "live-token",
	}
	encoded, err := json.Marshal(endpoint)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(endpointPath, encoded, 0o600); err != nil {
		t.Fatal(err)
	}
	original, err := os.ReadFile(endpointPath)
	if err != nil {
		t.Fatal(err)
	}
	sidecars, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/unreachable")
	err = owner.Send(sidecars, "fixture-service", "surface", json.RawMessage(`{"operation":"open"}`))
	if err == nil || !strings.Contains(err.Error(), "connect authenticated service") {
		t.Fatalf("connection error = %v", err)
	}
	current, err := os.ReadFile(endpointPath)
	if err != nil {
		t.Fatal(err)
	}
	if string(current) != string(original) {
		t.Fatalf("unreachable endpoint was replaced: %s", current)
	}
	sidecars.Stop()
}

// contract: sidecars.retain.sends-authoritative-layout, sidecars.retain.reports-service-failure
func TestPersistentRetainSendsOnlyLayoutSurfaces(t *testing.T) {
	root := t.TempDir()
	socketDirectory := support.SocketParent(t)
	socket := filepath.Join(socketDirectory, "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	writeHarnessEndpoint(t, root, socket)

	requests := make(chan map[string]any, 3)
	go func() {
		connection, err := listener.Accept()
		if err != nil {
			return
		}
		defer connection.Close()
		reader := bufio.NewReader(connection)
		answered := 0
		for {
			line, err := reader.ReadBytes('\n')
			if err != nil {
				return
			}
			var request map[string]any
			if json.Unmarshal(line, &request) != nil {
				return
			}
			var reply map[string]any
			switch request["operation"] {
			case "hello":
				// The service is of the installed version, so the retain replaces nothing.
				reply = map[string]any{"operation": "hello", "protocol": 1, "ok": true, "version": "0.0.1"}
			case "close-owner":
				reply = map[string]any{"operation": "closed-owner", "request": request["request"], "ok": true}
			case "shutdown":
				reply = map[string]any{"operation": "shutdown", "request": request["request"], "ok": true}
			case "retain":
				requests <- request
				answered++
				if answered <= 2 {
					reply = map[string]any{"operation": "retained", "request": request["request"], "ok": true, "closed": 2}
				} else {
					reply = map[string]any{"operation": "retained", "request": request["request"], "ok": false, "error": "retain failed in the service"}
				}
			}
			if reply != nil {
				encoded, _ := json.Marshal(reply)
				if _, err := connection.Write(append(encoded, '\n')); err != nil {
					return
				}
			}
		}
	}()

	declarations := support.HarnessDeclarations(t.TempDir())
	declarations[0].Version = "0.0.1"
	sidecars, err := NewSidecars(declarations, root)
	if err != nil {
		t.Fatal(err)
	}
	defer sidecars.Stop()
	// When the layout has no surface and this process sent no surface, it sends an empty array.
	if closed, err := sidecars.Retain([]host.RetainedSurface{}); err != nil || closed != 2 {
		t.Fatalf("retain with no surfaces = %d, %v; want the service's count 2", closed, err)
	}
	empty, _ := json.Marshal((<-requests)["surfaces"])
	if string(empty) != "[]" {
		t.Fatalf("retained surfaces = %s, want [] when no surface is kept", empty)
	}
	owner := support.NewSidecarRecorder(t, "/live")
	if err := owner.Send(sidecars, "fixture-service", "sent", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	closed, err := sidecars.Retain([]host.RetainedSurface{{Surface: "listed", Plugin: "probe", Root: "/project"}})
	if err != nil {
		t.Fatal(err)
	}
	if closed != 2 {
		t.Fatalf("closed = %d, want the service's count 2", closed)
	}
	request := <-requests
	got, _ := json.Marshal(request["surfaces"])
	want := `[{"root":"/project","surface":"listed"}]`
	if string(got) != want {
		t.Fatalf("retained surfaces = %s, want %s: only the authoritative layout surfaces", got, want)
	}
	if _, err := sidecars.Retain([]host.RetainedSurface{}); err == nil || !strings.Contains(err.Error(), "retain failed in the service") {
		t.Fatalf("a failed retain was not reported: %v", err)
	}
}

// A service is in no layout: a retain keeps the sessions of the services of the open windows, under the root of their requests and
// under each root that a sessions answer listed for them, and keeps none of a window that is not open (docs/spec/plugins.md#services).
// contract: sidecars.retain.keeps-the-services-of-open-windows
func TestPersistentRetainKeepsTheServicesOfOpenWindows(t *testing.T) {
	root := t.TempDir()
	socketDirectory := support.SocketParent(t)
	socket := filepath.Join(socketDirectory, "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	writeHarnessEndpoint(t, root, socket)
	entry := func(session, surface, root string) map[string]any {
		return map[string]any{"session": session, "surface": surface, "root": root, "creation": "c-" + session, "plugin": "probe",
			"size": map[string]any{"width": 640, "height": 384, "scale": 2}, "program": nil, "params": nil, "deferred": false, "started": true}
	}
	requests := make(chan map[string]any, 3)
	go func() {
		connection, err := listener.Accept()
		if err != nil {
			return
		}
		defer connection.Close()
		reader := bufio.NewReader(connection)
		for {
			line, err := reader.ReadBytes('\n')
			if err != nil {
				return
			}
			var request map[string]any
			if json.Unmarshal(line, &request) != nil {
				return
			}
			var reply map[string]any
			switch request["operation"] {
			case "hello":
				reply = map[string]any{"operation": "hello", "protocol": 1, "ok": true, "version": "0.0.1"}
			case "sessions":
				// The service holds a session of the service of main under the root of an earlier project, a session of the service of a
				// window that is not open and a session of a tab.
				reply = map[string]any{"operation": "sessions", "request": request["request"], "ok": true, "sessions": []any{
					entry("ses-main", "service/main/probe", "/earlier"), entry("ses-gone", "service/gone/probe", "/gone"), entry("ses-tab", "tab-a", "/project")}}
			case "retain":
				requests <- request
				reply = map[string]any{"operation": "retained", "request": request["request"], "ok": true, "closed": 0}
			}
			if reply != nil {
				encoded, _ := json.Marshal(reply)
				if _, err := connection.Write(append(encoded, '\n')); err != nil {
					return
				}
			}
		}
	}()

	declarations := support.HarnessDeclarations(t.TempDir())
	declarations[0].Version = "0.0.1"
	sidecars, err := NewSidecars(declarations, root)
	if err != nil {
		t.Fatal(err)
	}
	defer sidecars.Stop()
	open := map[string]bool{"main": true}
	sidecars.WindowOpen = func(name string) bool { return open[name] }
	// The page reads the sessions at its start, and the service of main then sends under the project that the window shows.
	if _, err := sidecars.OwnedSessions("fixture-service"); err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/live")
	if err := owner.Send(sidecars, "fixture-service", "service/main/probe", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	if _, err := sidecars.Retain([]host.RetainedSurface{{Surface: "tab-a", Plugin: "probe", Root: "/project"}}); err != nil {
		t.Fatal(err)
	}
	got, _ := json.Marshal((<-requests)["surfaces"])
	want := `[{"root":"/project","surface":"tab-a"},{"root":"/live","surface":"service/main/probe"},{"root":"/earlier","surface":"service/main/probe"}]`
	if string(got) != want {
		t.Fatalf("retained surfaces = %s, want %s: the layout and both roots of the service of the open window", got, want)
	}
	// A retain after the window closed keeps no session of its service.
	open["main"] = false
	if _, err := sidecars.Retain([]host.RetainedSurface{{Surface: "tab-a", Plugin: "probe", Root: "/project"}}); err != nil {
		t.Fatal(err)
	}
	got, _ = json.Marshal((<-requests)["surfaces"])
	if want := `[{"root":"/project","surface":"tab-a"}]`; string(got) != want {
		t.Fatalf("retained surfaces after the window closed = %s, want %s", got, want)
	}
}

// TestPersistentRetainInterruptedByStopSendsNothing verifies that, when Stop ends after Retain prepared the service and before it sent, retain is
// not sent and it fails with the stop. The retain of a window and Stop can overlap when the application ends.
// contract: sidecars.retain.rejects-after-stop
func TestPersistentRetainInterruptedByStopSendsNothing(t *testing.T) {
	root := t.TempDir()
	socketDirectory := support.SocketParent(t)
	socket := filepath.Join(socketDirectory, "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	writeHarnessEndpoint(t, root, socket)

	retains := make(chan map[string]any, 1)
	go func() {
		connection, err := listener.Accept()
		if err != nil {
			return
		}
		defer connection.Close()
		reader := bufio.NewReader(connection)
		for {
			line, err := reader.ReadBytes('\n')
			if err != nil {
				return
			}
			var request map[string]any
			if json.Unmarshal(line, &request) != nil {
				return
			}
			var reply map[string]any
			switch request["operation"] {
			case "hello":
				reply = map[string]any{"operation": "hello", "protocol": 1, "ok": true}
			case "close-owner":
				reply = map[string]any{"operation": "closed-owner", "request": request["request"], "ok": true}
			case "shutdown":
				reply = map[string]any{"operation": "shutdown", "request": request["request"], "ok": true}
			case "retain":
				retains <- request
				reply = map[string]any{"operation": "retained", "request": request["request"], "ok": true, "closed": 0}
			}
			if reply != nil {
				encoded, _ := json.Marshal(reply)
				if _, err := connection.Write(append(encoded, '\n')); err != nil {
					return
				}
			}
		}
	}()

	sidecars, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	sidecars.RetainSending = func(string) { sidecars.Stop() }
	_, err = sidecars.Retain([]host.RetainedSurface{})
	if err == nil || !strings.Contains(err.Error(), "sidecars are stopped") {
		t.Fatalf("retain interrupted by stop = %v, want the stopped error", err)
	}
	select {
	case request := <-retains:
		t.Fatalf("the service received a retain after stop: %v", request)
	default:
	}
}

// contract: sidecars.retain.skips-service-without-endpoint
func TestPersistentRetainSkipsAServiceWithoutEndpoint(t *testing.T) {
	sidecars, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	defer sidecars.Stop()
	closed, err := sidecars.Retain([]host.RetainedSurface{})
	if err != nil || closed != 0 {
		t.Fatalf("retain without a service = %d, %v; want 0 and no error without starting a service", closed, err)
	}
	if _, err := sidecars.Retain(nil); err == nil {
		t.Fatal("retain without a surfaces list was accepted")
	}
}

// TestAnUnansweredRetainEndsWithItsConnection verifies that a retain that the service reads and does not answer waits past any time
// limit and fails when its connection ends, and leaves no waiter (docs/spec/persistent-services.md#service-transport).
// contract: sidecars.retain.ends-by-its-answer-or-its-connection
func TestAnUnansweredRetainEndsWithItsConnection(t *testing.T) {
	root := t.TempDir()
	socketDirectory := support.SocketParent(t)
	socket := filepath.Join(socketDirectory, "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	writeHarnessEndpoint(t, root, socket)

	read := make(chan struct{}, 1)
	// The test sends on end when the service ends the connection that carried the retain.
	end := make(chan struct{})
	// revived closes when the host connected again after the end of that connection (V5-106).
	revived := make(chan struct{})
	go func() {
		connection, err := listener.Accept()
		if err != nil {
			return
		}
		func() {
			defer connection.Close()
			reader := bufio.NewReader(connection)
			for {
				line, err := reader.ReadBytes('\n')
				if err != nil {
					return
				}
				var request map[string]any
				if json.Unmarshal(line, &request) != nil {
					return
				}
				switch request["operation"] {
				case "hello":
					encoded, _ := json.Marshal(map[string]any{"operation": "hello", "protocol": 1, "ok": true})
					if _, err := connection.Write(append(encoded, '\n')); err != nil {
						return
					}
				case "retain":
					// The service reads the retain, does not answer it and ends the connection when the test says so.
					read <- struct{}{}
					<-end
					return
				}
			}
		}()
		// The host connects again after it read the endpoint and checked its process, which it does with a process of its own,
		// so the check ends only after that process ended. The service ends that connection before its hello, and the
		// restart fails without starting a process.
		again, err := listener.Accept()
		if err != nil {
			return
		}
		again.Close()
		close(revived)
	}()

	sidecars, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	defer sidecars.Stop()
	ended := make(chan error, 1)
	go func() {
		_, err := sidecars.Retain([]host.RetainedSurface{})
		ended <- err
	}()
	select {
	case <-read:
	case err := <-ended:
		t.Fatalf("the retain ended with %v before the service read it", err)
	}
	select {
	case err := <-ended:
		t.Fatalf("the retain ended with %v while its connection was open", err)
	default:
	}
	close(end)
	err = <-ended
	<-revived
	if err == nil {
		t.Fatal("a retain that the service did not answer succeeded")
	}
	if want := "sidecar fixture-service: retain: the service connection ended before the answer"; err.Error() != want {
		t.Fatalf("retain error = %q, want %q when its connection ends", err, want)
	}
}

// contract: sidecars-transport.persistent.revives-a-lost-connection
func TestPersistentTransportRevivesLostConnectionWithoutSend(t *testing.T) {
	root := t.TempDir()
	socketDirectory := support.SocketParent(t)
	socket := filepath.Join(socketDirectory, "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	writeHarnessEndpoint(t, root, socket)

	// The first connection returns one request and then cuts itself. The connection made again is not closed:
	// the cut must happen only once so that the restart also happens only once.
	serverDone := make(chan struct{})
	go func() {
		defer close(serverDone)
		for index := 0; index < 2; index++ {
			connection, err := listener.Accept()
			if err != nil {
				return
			}
			keepOpen := index == 1
			go func() {
				defer connection.Close()
				reader := bufio.NewReader(connection)
				line, err := reader.ReadBytes('\n')
				if err != nil {
					return
				}
				if _, err := io.WriteString(connection, `{"operation":"hello","protocol":1,"ok":true}`+"\n"); err != nil {
					return
				}
				for {
					line, err = reader.ReadBytes('\n')
					if err != nil {
						return
					}
					var request map[string]any
					if keepOpen && json.Unmarshal(line, &request) == nil && request["operation"] == "close-owner" {
						reply, _ := json.Marshal(map[string]any{"operation": "closed-owner", "request": request["request"], "ok": false, "error": "test close"})
						_, _ = connection.Write(append(reply, '\n'))
						return
					}
					if _, err := connection.Write(line); err != nil {
						return
					}
					if !keepOpen {
						return
					}
				}
			}()
		}
	}()

	sidecars, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/only")
	if err := owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	first := owner.Next(t)
	if first.Surface != "surface-1" || string(first.Body) != `{"operation":"open"}` {
		t.Fatalf("the first message was not the open echo: %v %s", first.Surface, first.Body)
	}

	// When the connection is cut, it must be connected again without a send; the connection event is the evidence (V5-106).
	revived := owner.Next(t)
	if revived.Surface != "surface-1" {
		t.Fatalf("the connection notice went to %q", revived.Surface)
	}
	var notice map[string]any
	if err := json.Unmarshal(revived.Body, &notice); err != nil {
		t.Fatalf("the connection notice is not JSON: %v", err)
	}
	if notice["event"] != "connection" || notice["connected"] != true {
		t.Fatalf("the connection notice is not a successful reconnection: %v", notice)
	}

	// The next send passes through the connection made again.
	if err := owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"input"}`)); err != nil {
		t.Fatal(err)
	}
	echoed := owner.Next(t)
	if echoed.Surface != "surface-1" || string(echoed.Body) != `{"operation":"input"}` {
		t.Fatalf("the input did not ride the revived connection: %v %s", echoed.Surface, echoed.Body)
	}

	sidecars.Stop()
	listener.Close()
	<-serverDone
}

// contract: sidecars-transport.persistent.revive-failure-is-reported
func TestPersistentTransportReportsFailedReviveToOwner(t *testing.T) {
	root := t.TempDir()
	socketDirectory := support.SocketParent(t)
	socket := filepath.Join(socketDirectory, "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	writeHarnessEndpoint(t, root, socket)

	// The first connection returns one request and cuts only after the receiver closed. The connection of the restart
	// must be refused instead of piling up in the queue so that the failure notification arrives deterministically.
	closed := make(chan struct{})
	serverDone := make(chan struct{})
	go func() {
		defer close(serverDone)
		connection, err := listener.Accept()
		if err != nil {
			return
		}
		defer connection.Close()
		reader := bufio.NewReader(connection)
		if _, err := reader.ReadBytes('\n'); err != nil {
			return
		}
		if _, err := io.WriteString(connection, `{"operation":"hello","protocol":1,"ok":true}`+"\n"); err != nil {
			return
		}
		line, err := reader.ReadBytes('\n')
		if err != nil {
			return
		}
		if _, err := connection.Write(line); err != nil {
			return
		}
		// Cuts the connection only after the receiver closed.
		<-closed
	}()

	sidecars, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/only")
	if err := owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	first := owner.Next(t)
	if first.Surface != "surface-1" || string(first.Body) != `{"operation":"open"}` {
		t.Fatalf("the first message was not the open echo: %v %s", first.Surface, first.Body)
	}

	// The connection is cut after the receiver closed first. The pid of the endpoint is this check process, so
	// it is alive, and the restart tries to connect to the same socket and is refused.
	listener.Close()
	close(closed)
	<-serverDone

	// When the restart fails, the connection loss and its reason are announced to the surface (V5-106).
	failure := owner.Next(t)
	if failure.Surface != "surface-1" {
		t.Fatalf("the failure notice went to %q", failure.Surface)
	}
	var notice map[string]any
	if err := json.Unmarshal(failure.Body, &notice); err != nil {
		t.Fatalf("the failure notice is not JSON: %v", err)
	}
	if notice["event"] != "connection" || notice["connected"] != false {
		t.Fatalf("the failure notice is not a failed reconnection: %v", notice)
	}
	reason, _ := notice["reason"].(string)
	if reason == "" {
		t.Fatal("the failure notice carries no restart reason")
	}
	sidecars.Stop()
}

// isConnectionNotice tells whether a sidecar message carries the connection notice of a persistent service.
func isConnectionNotice(message SidecarMessage) bool {
	var body map[string]any
	return json.Unmarshal(message.Body, &body) == nil && body["event"] == "connection"
}

// contract: sidecars-transport.persistent.connection-notice-reaches-only-senders
func TestPersistentConnectionNoticeReachesOnlyTheSurfacesThatSent(t *testing.T) {
	root := t.TempDir()
	socketDirectory := support.SocketParent(t)
	socket := filepath.Join(socketDirectory, "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	writeHarnessEndpoint(t, root, socket)

	// The first connection returns one request and ends after the listener closed, so the revival is refused and the
	// next send starts the connection that announces the reconnection.
	closed := make(chan struct{})
	serverDone := make(chan struct{})
	go func() {
		defer close(serverDone)
		connection, err := listener.Accept()
		if err != nil {
			return
		}
		defer connection.Close()
		reader := bufio.NewReader(connection)
		if _, err := reader.ReadBytes('\n'); err != nil {
			return
		}
		if _, err := io.WriteString(connection, `{"operation":"hello","protocol":1,"ok":true}`+"\n"); err != nil {
			return
		}
		line, err := reader.ReadBytes('\n')
		if err != nil {
			return
		}
		if _, err := connection.Write(line); err != nil {
			return
		}
		<-closed
	}()

	folder := t.TempDir()
	support.Fixture(t, folder, "stdio", "on any echo\n")
	declarations := append(support.HarnessDeclarations(folder), SidecarDeclaration{Name: "fixture-stdio", Folder: folder,
		Data: []byte(`{"executable":"stdio","displayName":"soksak://sidecar/probe","protocol":1}`)})
	sidecars, err := NewSidecars(declarations, root)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(sidecars.Stop)
	sender := support.NewSidecarRecorder(t, "/sender")
	other := support.NewSidecarRecorder(t, "/other")
	if err := sender.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	if first := sender.Next(t); first.Surface != "surface-1" || string(first.Body) != `{"operation":"open"}` {
		t.Fatalf("the first message was not the open echo: %v %s", first.Surface, first.Body)
	}
	if err := other.Send(sidecars, "fixture-stdio", "surface-2", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	if first := other.Next(t); first.Sidecar != "fixture-stdio" || first.Surface != "surface-2" {
		t.Fatalf("the first message was not the standard input echo: %v %v %s", first.Sidecar, first.Surface, first.Body)
	}

	listener.Close()
	close(closed)
	<-serverDone
	if failure := sender.Next(t); failure.Surface != "surface-1" || !isConnectionNotice(failure) {
		t.Fatalf("the failed revival was not announced to the surface that sent: %v %s", failure.Surface, failure.Body)
	}

	// The send that connects again announces the connection before it returns.
	revived, err := net.Listen("unix", filepath.Join(socketDirectory, "r.sock"))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { revived.Close() })
	writeHarnessEndpoint(t, root, filepath.Join(socketDirectory, "r.sock"))
	go func() {
		connection, err := revived.Accept()
		if err != nil {
			return
		}
		defer connection.Close()
		reader := bufio.NewReader(connection)
		if _, err := reader.ReadBytes('\n'); err != nil {
			return
		}
		if _, err := io.WriteString(connection, `{"operation":"hello","protocol":1,"ok":true}`+"\n"); err != nil {
			return
		}
		for {
			line, err := reader.ReadBytes('\n')
			if err != nil {
				return
			}
			var request map[string]any
			if json.Unmarshal(line, &request) == nil && request["operation"] == "close-owner" {
				reply, _ := json.Marshal(map[string]any{"operation": "closed-owner", "request": request["request"], "ok": false, "error": "test close"})
				_, _ = connection.Write(append(reply, '\n'))
				return
			}
			if _, err := connection.Write(line); err != nil {
				return
			}
		}
	}()
	if err := sender.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"input"}`)); err != nil {
		t.Fatal(err)
	}
	announced := false
	for range 2 {
		if message := sender.Next(t); message.Surface == "surface-1" && isConnectionNotice(message) {
			announced = true
		}
	}
	if !announced {
		t.Fatal("the surface that sent to the service received no connection notice")
	}
	for {
		message, ok := other.Pending()
		if !ok {
			break
		}
		if isConnectionNotice(message) {
			t.Fatalf("a surface that never sent to %s received its connection notice: %v %v %s", "fixture-service", message.Sidecar, message.Surface, message.Body)
		}
	}
}

// serveOneBadLine replies to hello on one connection, receives one request line, and then writes payload. When the host closes the connection, it
// closes closed. If the host closes before payload is fully written, the write error is the expected result.
func serveOneBadLine(t *testing.T, payload []byte) (root string, closed <-chan struct{}) {
	t.Helper()
	root = t.TempDir()
	socketDirectory := support.SocketParent(t)
	socket := filepath.Join(socketDirectory, "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { listener.Close() })
	writeHarnessEndpoint(t, root, socket)
	done := make(chan struct{})
	go func() {
		defer close(done)
		connection, err := listener.Accept()
		if err != nil {
			return
		}
		defer connection.Close()
		reader := bufio.NewReader(connection)
		if _, err := reader.ReadBytes('\n'); err != nil {
			return
		}
		if _, err := io.WriteString(connection, `{"operation":"hello","protocol":1,"ok":true}`+"\n"); err != nil {
			return
		}
		if _, err := reader.ReadBytes('\n'); err != nil {
			return
		}
		go connection.Write(payload)
		// When the host closes the connection, the read ends with EOF.
		io.Copy(io.Discard, reader)
	}()
	return root, done
}

func expectConnectionFailure(t *testing.T, payload []byte, reason string) {
	t.Helper()
	root, closed := serveOneBadLine(t, payload)
	sidecars, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(sidecars.Stop)
	owner := support.NewSidecarRecorder(t, "/only")
	if err := owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	if failure := owner.Failure(t); failure.Sidecar != "fixture-service" || failure.Surface != "surface-1" || !strings.HasPrefix(failure.Reason, reason) {
		t.Fatalf("failure = %+v, want reason %q", failure, reason)
	}
	if message, ok := owner.Pending(); ok {
		t.Fatalf("the bad line was delivered as a message: %+v", message)
	}
	<-closed
}

// contract: sidecars-transport.persistent.invalid-event-fails-the-connection
func TestPersistentTransportFailsTheConnectionOnAnInvalidEvent(t *testing.T) {
	expectConnectionFailure(t, []byte(`{"surface":5,"body":{}}`+"\n"), "invalid message: ")
	expectConnectionFailure(t, []byte("not json\n"), "invalid message: ")
}

// contract: sidecars-transport.persistent.oversize-line-fails-the-connection
func TestPersistentTransportFailsTheConnectionOnAnOversizeLine(t *testing.T) {
	expectConnectionFailure(t, bytes.Repeat([]byte("x"), support.MessageLimit+2), fmt.Sprintf("message exceeds %d bytes", support.MessageLimit))
}

// The start of a persistent sidecar (the service connection and hello) does not make the send to another sidecar wait. The service holds
// its answer to hello until the send to another sidecar that is already running returned, so a send that waits for the start does not
// return, and the check stops at the limit of its runner.
// contract: sidecars.send.start-does-not-block-other-sidecars
func TestPersistentStartDoesNotDelayOtherSidecars(t *testing.T) {
	root := t.TempDir()
	socketDirectory := support.SocketParent(t)
	socket := filepath.Join(socketDirectory, "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	writeHarnessEndpoint(t, root, socket)
	helloSeen := make(chan struct{})
	release := make(chan struct{})
	go func() {
		connection, err := listener.Accept()
		if err != nil {
			return
		}
		defer connection.Close()
		reader := bufio.NewReader(connection)
		if _, err := reader.ReadBytes('\n'); err != nil {
			return
		}
		close(helloSeen)
		<-release
		_, _ = io.WriteString(connection, `{"operation":"hello","protocol":1,"ok":true}`+"\n")
		// The service answers close-owner and shutdown, and the answers end the close of the stop.
		for {
			line, err := reader.ReadBytes('\n')
			if err != nil {
				return
			}
			var request map[string]any
			if json.Unmarshal(line, &request) != nil {
				return
			}
			var reply map[string]any
			switch request["operation"] {
			case "close-owner":
				reply = map[string]any{"operation": "closed-owner", "request": request["request"], "ok": true}
			case "shutdown":
				reply = map[string]any{"operation": "shutdown", "request": request["request"], "ok": true}
			}
			if reply != nil {
				encoded, _ := json.Marshal(reply)
				if _, err := connection.Write(append(encoded, '\n')); err != nil {
					return
				}
			}
			if request["operation"] == "shutdown" {
				return
			}
		}
	}()
	folder := t.TempDir()
	support.Fixture(t, folder, "fast", "on any echo\n")
	declarations := append(support.HarnessDeclarations(folder), SidecarDeclaration{Name: "fixture-fast", Folder: folder,
		Data: []byte(`{"executable":"fast","displayName":"soksak://sidecar/probe","protocol":1}`)})
	sidecars, err := NewSidecars(declarations, root)
	if err != nil {
		t.Fatal(err)
	}
	defer sidecars.Stop()
	owner := support.NewSidecarRecorder(t, "/start")
	if err := owner.Send(sidecars, "fixture-fast", "fast-surface", json.RawMessage(`{"data":"start"}`)); err != nil {
		t.Fatalf("fast start: %v", err)
	}
	started := make(chan error, 1)
	go func() {
		started <- owner.Send(sidecars, "fixture-service", "service-surface", json.RawMessage(`{"operation":"open"}`))
	}()
	<-helloSeen
	if err := owner.Send(sidecars, "fixture-fast", "fast-surface", json.RawMessage(`{"data":"during"}`)); err != nil {
		t.Fatalf("fast send during the service start: %v", err)
	}
	close(release)
	if err := <-started; err != nil {
		t.Fatalf("service start: %v", err)
	}
	// The service answers close-owner and shutdown, which end the stop; a stop that waits past them stops at the limit of the runner.
	sidecars.Stop()
}

// The stop waits for no start: a stop during the start of a service returns before the service answers its hello, the send that
// waited for that start fails as a send after the stop, and the start that ends later closes the connection that it opened
// (docs/spec/sidecars.md#declaration-and-startup).
// contract: sidecars.stop.waits-for-no-start
func TestTheStopDoesNotWaitForAStart(t *testing.T) {
	root := t.TempDir()
	socket := filepath.Join(support.SocketParent(t), "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	writeHarnessEndpoint(t, root, socket)
	helloSeen := make(chan struct{})
	release := make(chan struct{})
	ended := make(chan struct{})
	go func() {
		defer close(ended)
		connection, err := listener.Accept()
		if err != nil {
			return
		}
		defer connection.Close()
		reader := bufio.NewReader(connection)
		if _, err := reader.ReadBytes('\n'); err != nil {
			return
		}
		close(helloSeen)
		<-release
		_, _ = io.WriteString(connection, `{"operation":"hello","protocol":1,"ok":true}`+"\n")
		// The start that ends after the stop closes its connection, so the service reads to the end.
		for {
			if _, err := reader.ReadBytes('\n'); err != nil {
				return
			}
		}
	}()
	sidecars, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/stop")
	started := make(chan error, 1)
	go func() {
		started <- owner.Send(sidecars, "fixture-service", "surface", json.RawMessage(`{"operation":"open"}`))
	}()
	<-helloSeen
	stopped := make(chan struct{})
	go func() {
		sidecars.Stop()
		close(stopped)
	}()
	// The stop returns while the service has not answered its hello: its return is the event, and the hello is released only
	// after it. A stop that waits for the start never returns, and the runner reports the stop.
	<-stopped
	close(release)
	if err := <-started; err == nil || err.Error() != "sidecars are stopped" {
		t.Fatalf("the send that waited for the start = %v, want the failure of a send after the stop", err)
	}
	// The start that ended after the stop closes its connection, which ends the read of the service.
	<-ended
}

// holdPipe makes the FIFO path and holds its write end until the check ends. A fixture process that reads it ends at the end
// of the check, also when the check is killed, because the kernel then closes the write end.
func holdPipe(t *testing.T, path string) {
	t.Helper()
	if err := testplatform.MakeFifo(path); err != nil {
		t.Fatal(err)
	}
	// A read-write open does not wait for a reader, and the check holds the only writer.
	hold, err := os.OpenFile(path, os.O_RDWR, 0)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := hold.Close(); err != nil {
			t.Error(err)
		}
	})
}

// unansweredHelloService serves one connection whose hello it reads and does not answer: it signals read after the hello and
// closes the connection when end closes.
func unansweredHelloService(t *testing.T, root string) (read, end chan struct{}) {
	t.Helper()
	socket := filepath.Join(support.SocketParent(t), "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { listener.Close() })
	writeHarnessEndpoint(t, root, socket)
	read, end = make(chan struct{}), make(chan struct{})
	go func() {
		connection, err := listener.Accept()
		if err != nil {
			return
		}
		defer connection.Close()
		_, _ = bufio.NewReader(connection).ReadBytes('\n')
		close(read)
		<-end
	}()
	return read, end
}

// A start whose service reads the hello and does not answer waits past any time limit and fails when the connection ends.
// contract: sidecars-transport.hello.ends-by-its-reply-its-connection-or-the-stop
func TestAnUnansweredHelloEndsWithItsConnection(t *testing.T) {
	root := t.TempDir()
	read, end := unansweredHelloService(t, root)
	sidecars, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(sidecars.Stop)
	owner := support.NewSidecarRecorder(t, "/hello")
	sent := make(chan error, 1)
	go func() {
		sent <- owner.Send(sidecars, "fixture-service", "surface", json.RawMessage(`{"operation":"open"}`))
	}()
	<-read
	select {
	case early := <-sent:
		t.Fatalf("the start ended with %v while the connection of its hello was open", early)
	default:
	}
	close(end)
	// A start that waits past the end of its connection stops at the limit of the runner.
	err = <-sent
	if want := "sidecar fixture-service: the service connection ended before the hello answer"; err == nil || err.Error() != want {
		t.Fatalf("the unanswered hello ended with %v, want %q", err, want)
	}
}

// A stop ends a start whose hello the service does not answer: the start fails with "sidecars are stopped" and the stop returns.
// contract: sidecars-transport.hello.ends-by-its-reply-its-connection-or-the-stop
func TestAStopEndsAStartWhoseHelloIsNotAnswered(t *testing.T) {
	root := t.TempDir()
	read, end := unansweredHelloService(t, root)
	t.Cleanup(func() { close(end) })
	sidecars, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/hello")
	sent := make(chan error, 1)
	go func() {
		sent <- owner.Send(sidecars, "fixture-service", "surface", json.RawMessage(`{"operation":"open"}`))
	}()
	<-read
	// A stop that waits for the hello does not return, and the check stops at the limit of its runner.
	sidecars.Stop()
	if err := <-sent; err == nil || err.Error() != "sidecars are stopped" {
		t.Fatalf("the start ended with %v, want sidecars are stopped", err)
	}
}

// A newly started service that prints no endpoint keeps its start waiting past any time limit: a stop ends and reaps the service
// and fails the start with "sidecars are stopped".
// contract: sidecars-transport.startup.ends-by-the-line-the-exit-or-the-stop
func TestAStopEndsAStartWhoseServicePrintsNoEndpoint(t *testing.T) {
	folder := t.TempDir()
	started := filepath.Join(folder, "started")
	if err := testplatform.MakeFifo(started); err != nil {
		t.Fatal(err)
	}
	hold := filepath.Join(folder, "hold")
	holdPipe(t, hold)
	support.Fixture(t, folder, "service", "record-pid "+started+"\nhold "+hold+"\n")
	root := t.TempDir()
	sidecars, err := NewSidecars(support.HarnessDeclarations(folder), root)
	if err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/startup")
	sent := make(chan error, 1)
	go func() {
		sent <- owner.Send(sidecars, "fixture-service", "surface", json.RawMessage(`{"operation":"open"}`))
	}()
	// The read ends when the service wrote its pid.
	data, err := os.ReadFile(started)
	if err != nil {
		t.Fatal(err)
	}
	pid, err := strconv.Atoi(strings.TrimSpace(string(data)))
	if err != nil {
		t.Fatal(err)
	}
	select {
	case early := <-sent:
		t.Fatalf("the start ended with %v while the service ran without an endpoint", early)
	default:
	}
	// A stop that waits for the endpoint does not return, and the check stops at the limit of its runner.
	sidecars.Stop()
	if err := <-sent; err == nil || err.Error() != "sidecars are stopped" {
		t.Fatalf("the start ended with %v, want sidecars are stopped", err)
	}
	// The start reaped the service before it failed, so no process has its pid.
	if err := testplatform.ProcessAbsent(pid); err != nil {
		t.Fatalf("the service %d is not reaped: %v", pid, err)
	}
}

// The standard error of a newly started service accumulates in the log named after that executable in the configuration directory.
// contract: log.service.standard-error-goes-to-service-log
func TestPersistentServiceWritesItsStandardErrorToItsLog(t *testing.T) {
	folder := t.TempDir()
	support.Fixture(t, folder, "service", "stderr service line\nexit 0\n")
	config := t.TempDir()
	sidecars, err := NewSidecars(support.HarnessDeclarations(folder), config)
	if err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/exit")
	if err := support.SendOpen(sidecars, owner); err == nil {
		t.Fatal("the service that exits started")
	}
	data, err := os.ReadFile(filepath.Join(config, "logs", "service.log"))
	if err != nil {
		t.Fatal(err)
	}
	if string(data) != "service line\n" {
		t.Fatalf("service log %q", data)
	}
}

// When the service log cannot be opened, the service is not started and it fails with a fixed sentence.
// contract: log.service.open-failure-fails-start
func TestPersistentStartFailsWhenTheServiceLogCannotOpen(t *testing.T) {
	folder := t.TempDir()
	started := filepath.Join(folder, "started")
	support.Fixture(t, folder, "service", "touch "+started+"\nexit 0\n")
	config := t.TempDir()
	// When logs is a file, the log directory cannot be created.
	if err := os.WriteFile(filepath.Join(config, "logs"), nil, 0o600); err != nil {
		t.Fatal(err)
	}
	sidecars, err := NewSidecars(support.HarnessDeclarations(folder), config)
	if err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/exit")
	err = support.SendOpen(sidecars, owner)
	if want := "sidecar fixture-service: service log: create logs directory: "; err == nil || !strings.HasPrefix(err.Error(), want) {
		t.Fatalf("service log failure = %v, want prefix %q", err, want)
	}
	if _, err := os.Stat(started); !os.IsNotExist(err) {
		t.Fatalf("the service started: %v", err)
	}
}

// When a newly started service ends before it prints the endpoint, the start fails with a fixed sentence.
// contract: sidecars-transport.startup.exits-before-endpoint
func TestPersistentStartFailsWhenTheServiceExitsBeforeItsEndpoint(t *testing.T) {
	folder := t.TempDir()
	support.Fixture(t, folder, "service", "exit 0\n")
	sidecars, err := NewSidecars(support.HarnessDeclarations(folder), t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/exit")
	err = support.SendOpen(sidecars, owner)
	if want := "sidecar fixture-service: service exited before endpoint"; err == nil || err.Error() != want {
		t.Fatalf("exited service = %v, want %q", err, want)
	}
}

// serveHelloVersion answers the hello of one connection with version, or without a version when it is nil, and then
// echoes each surface request.
func serveHelloVersion(t *testing.T, listener net.Listener, version *string) {
	t.Helper()
	go func() {
		connection, err := listener.Accept()
		if err != nil {
			return
		}
		defer connection.Close()
		reader := bufio.NewReader(connection)
		for {
			line, err := reader.ReadBytes('\n')
			if err != nil {
				return
			}
			var request map[string]any
			if json.Unmarshal(line, &request) != nil {
				return
			}
			var reply []byte
			if request["operation"] == "hello" {
				answer := map[string]any{"operation": "hello", "protocol": 1, "ok": true}
				if version != nil {
					answer["version"] = *version
				}
				reply, _ = json.Marshal(answer)
			} else {
				reply = line[:len(line)-1]
			}
			if _, err := connection.Write(append(reply, '\n')); err != nil {
				return
			}
		}
	}()
}

// contract: sidecars.protocol.reply-cids-reach-the-owner
func TestAMessageOfAPersistentServiceReachesItsOwnerWithTheIdentifiersOfItsRequest(t *testing.T) {
	// The replies are records: without a writer of this test the host holds them for the writer of the next test.
	support.StartWriter(t, t.TempDir())
	root := t.TempDir()
	socket := filepath.Join(support.SocketParent(t), "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	writeHarnessEndpoint(t, root, socket)
	serveHelloVersion(t, listener, nil)
	sidecars, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	defer sidecars.Stop()
	owner := support.NewSidecarRecorder(t, "/cids")
	if err := owner.SendWithCids(sidecars, "fixture-service", "surface", json.RawMessage(`{"operation":"input"}`), []string{"view-a.1"}); err != nil {
		t.Fatal(err)
	}
	if got := owner.Next(t).Cids; len(got) != 1 || got[0] != "view-a.1" {
		t.Fatalf("the message names %v, want the identifier of its request", got)
	}
}

// contract: sidecars-transport.hello.reports-a-service-of-another-version
func TestPersistentServiceOfAnotherVersionIsReportedOutdated(t *testing.T) {
	old := "0.0.6"
	cases := []struct {
		name    string
		version *string
		want    []host.OutdatedSidecar
	}{
		{"another version", &old, []host.OutdatedSidecar{{Sidecar: "fixture-service", Running: &old, Installed: text("0.0.7"), Sessions: 1, Surfaces: []string{"surface"}}}},
		{"no version", nil, []host.OutdatedSidecar{{Sidecar: "fixture-service", Running: nil, Installed: text("0.0.7"), Sessions: 1, Surfaces: []string{"surface"}}}},
		{"the installed version", text("0.0.7"), []host.OutdatedSidecar{}},
	}
	for _, item := range cases {
		t.Run(item.name, func(t *testing.T) {
			root := t.TempDir()
			socketDirectory := support.SocketParent(t)
			socket := filepath.Join(socketDirectory, "s.sock")
			listener, err := net.Listen("unix", socket)
			if err != nil {
				t.Fatal(err)
			}
			defer listener.Close()
			writeHarnessEndpoint(t, root, socket)
			serveHelloVersion(t, listener, item.version)
			declarations := support.HarnessDeclarations(t.TempDir())
			declarations[0].Version = "0.0.7"
			sidecars, err := NewSidecars(declarations, root)
			if err != nil {
				t.Fatal(err)
			}
			defer sidecars.Stop()
			owner := support.NewSidecarRecorder(t, "/outdated")
			if err := owner.Send(sidecars, "fixture-service", "surface", json.RawMessage(`{"operation":"open"}`)); err != nil {
				t.Fatal(err)
			}
			owner.Next(t)
			got, _ := json.Marshal(sidecars.Outdated())
			want, _ := json.Marshal(item.want)
			if string(got) != string(want) {
				t.Fatalf("outdated = %s, want %s", got, want)
			}
		})
	}
}

// text is a pointer to value.
func text(value string) *string { return &value }

// recordText gives the records written so far as the text of a log.
type recordText func() string

func (r recordText) String() string { return r() }

// syncBuffer is a log writer that the test and the reader goroutines share.
type syncBuffer struct {
	mutex  sync.Mutex
	buffer bytes.Buffer
}

func (b *syncBuffer) Write(data []byte) (int, error) {
	b.mutex.Lock()
	defer b.mutex.Unlock()
	return b.buffer.Write(data)
}

func (b *syncBuffer) String() string {
	b.mutex.Lock()
	defer b.mutex.Unlock()
	return b.buffer.String()
}

// contract: sidecars-transport.persistent.lost-connection-writes-an-error-line
func TestPersistentTransportWritesAnErrorLineForALostConnection(t *testing.T) {
	logged := recordText(support.CaptureLog(t))
	root := t.TempDir()
	socketDirectory := support.SocketParent(t)
	socket := filepath.Join(socketDirectory, "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	writeHarnessEndpoint(t, root, socket)
	// The first connection answers hello and one request and then ends; the second stays open until the host stops.
	go func() {
		for index := 0; index < 2; index++ {
			connection, err := listener.Accept()
			if err != nil {
				return
			}
			go func() {
				defer connection.Close()
				reader := bufio.NewReader(connection)
				if _, err := reader.ReadBytes('\n'); err != nil {
					return
				}
				if _, err := io.WriteString(connection, `{"operation":"hello","protocol":1,"ok":true}`+"\n"); err != nil {
					return
				}
				line, err := reader.ReadBytes('\n')
				if err != nil {
					return
				}
				if _, err := connection.Write(line); err != nil {
					return
				}
				if index == 0 {
					return
				}
				_, _ = reader.ReadBytes('\n')
			}()
		}
	}()
	sidecars, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/only")
	if err := owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	owner.Next(t) // the open echo
	owner.Next(t) // the connection notice of the reconnection
	sidecars.Stop()
	listener.Close()
	count := strings.Count(logged.String(), "error host sidecar fixture-service: connection lost; restarted (end: eof, waiting: 0)\n")
	if count != 1 {
		t.Fatalf("the log has %d lines of the lost connection: %q", count, logged.String())
	}
}

// replaceService is the peer of the host that a persistent service has on its endpoint socket (a message of a surface has no operation at its top level): the host replaces it. Its first connection reports the old version,
// acknowledges close-owner and shutdown and then ends; its second connection reports the installed version.
type replaceService struct {
	listener   net.Listener
	mutex      sync.Mutex
	operations []string
	second     chan struct{}
	// afterShutdown runs after the service answered shutdown, while its process still runs.
	process *exec.Cmd
	// folder holds the executable that the host starts for the installed service: it announces the endpoint of this
	// service and keeps a process of its own.
	folder    string
	endsAfter time.Duration
	// hold, when set, keeps the first service from answering close-owner until it is closed; closeOwner receives a
	// signal for each close-owner that the first service read.
	hold       chan struct{}
	closeOwner chan struct{}
	// firstEnded, when set, is closed when the connection of the first service ends.
	firstEnded chan struct{}
	endedAt    time.Time
	ended      sync.WaitGroup
	secondAt   time.Time
}

func serveReplaceService(t *testing.T, root, oldVersion, installedVersion string) *replaceService {
	t.Helper()
	socketDirectory := support.SocketParent(t)
	socket := filepath.Join(socketDirectory, "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { listener.Close() })
	writeHarnessEndpoint(t, root, socket)
	// The endpoint names a process that stands for the service and ends when the service shuts down. It reads its input, whose
	// write end the check holds, so it runs until the fixture ends it and ends with the check process also when the check is
	// killed.
	process := exec.Command("cat")
	if _, err := process.StdinPipe(); err != nil {
		t.Fatal(err)
	}
	if err := process.Start(); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { process.Process.Kill(); process.Wait() })
	endpoint, err := os.ReadFile(filepath.Join(root, "services", "service", "endpoint.json"))
	if err != nil {
		t.Fatal(err)
	}
	var fields map[string]any
	if err := json.Unmarshal(endpoint, &fields); err != nil {
		t.Fatal(err)
	}
	fields["pid"] = process.Process.Pid
	if endpoint, err = json.Marshal(fields); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(root, "services", "service", "endpoint.json"), endpoint, 0o600); err != nil {
		t.Fatal(err)
	}
	folder := t.TempDir()
	installedPID := filepath.Join(folder, "installed.pid")
	support.Fixture(t, folder, "service", "record-pid "+installedPID+"\nendpoint "+socket+" harness-token\nsleep 20\n")
	// The installed service process that the host starts for the fixture ends with the test.
	t.Cleanup(func() {
		data, err := os.ReadFile(installedPID)
		if err != nil {
			return // default: the host started no installed service in this test, so no process remains.
		}
		pid, err := strconv.Atoi(strings.TrimSpace(string(data)))
		if err != nil {
			t.Errorf("installed service pid file: %v", err)
			return
		}
		// The host starts a persistent service and does not wait for it after its endpoint line, because the service lives longer
		// than the host; the host runs in the test process, so the service is a child of that process, and the wait returns at its
		// exit and reaps it. ECHILD answers for a service that the host reaped when it stopped the service before its endpoint
		// line. A process that the kill does not end leaves the check to the limit of its runner; the return of the wait is the end
		// of the service.
		if err := testplatform.EndChildProcess(pid); err != nil {
			t.Errorf("installed service: %v", err)
		}
	})
	service := &replaceService{listener: listener, second: make(chan struct{}), process: process, folder: folder}
	go func() {
		for index := 0; ; index++ {
			connection, err := listener.Accept()
			if err != nil {
				return
			}
			version := oldVersion
			if index > 0 {
				version = installedVersion
				select {
				case <-service.second:
				default:
					service.secondAt = time.Now()
					close(service.second)
				}
			}
			go func(first bool) {
				defer connection.Close()
				if first && service.firstEnded != nil {
					defer close(service.firstEnded)
				}
				reader := bufio.NewReader(connection)
				for {
					line, err := reader.ReadBytes('\n')
					if err != nil {
						return
					}
					var request map[string]any
					if json.Unmarshal(line, &request) != nil {
						return
					}
					operation, _ := request["operation"].(string)
					if first {
						service.mutex.Lock()
						service.operations = append(service.operations, operation)
						service.mutex.Unlock()
					}
					var reply []byte
					switch operation {
					case "hello":
						reply, _ = json.Marshal(map[string]any{"operation": "hello", "protocol": 1, "ok": true, "version": version})
					case "close-owner":
						if first && service.closeOwner != nil {
							service.closeOwner <- struct{}{}
						}
						if first && service.hold != nil {
							<-service.hold
						}
						reply, _ = json.Marshal(map[string]any{"operation": "closed-owner", "request": request["request"], "ok": true})
					case "shutdown":
						reply, _ = json.Marshal(map[string]any{"operation": "shutdown", "request": request["request"], "ok": true})
					case "retain":
						reply, _ = json.Marshal(map[string]any{"operation": "retained", "request": request["request"], "ok": true, "closed": 0})
					default:
						reply = line[:len(line)-1]
					}
					if _, err := connection.Write(append(reply, '\n')); err != nil {
						return
					}
					if operation == "shutdown" {
						// The process of the service ends after the answer, as that of a real service does. endsAfter delays that end so that
						// a host that does not wait for it starts the installed service first: the order of the two ends decides the check, and
						// a host that waits for the end passes at any delay.
						service.ended.Add(1)
						time.AfterFunc(service.endsAfter, func() {
							defer service.ended.Done()
							service.endedAt = time.Now()
							service.process.Process.Kill()
						})
						return
					}
				}
			}(index == 0)
		}
	}()
	return service
}

func (s *replaceService) received() []string {
	s.mutex.Lock()
	defer s.mutex.Unlock()
	return append([]string{}, s.operations...)
}

func replaceSidecars(t *testing.T, root string, service *replaceService) *host.Sidecars {
	t.Helper()
	declarations := support.HarnessDeclarations(service.folder)
	declarations[0].Version = "0.0.7"
	declarations[0].Dependents = []string{"probe"}
	sidecars, err := NewSidecars(declarations, root)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(sidecars.Stop)
	return sidecars
}

// contract: sidecars-transport.replace.replaces-an-outdated-service
func TestAnOutdatedServiceIsReplaced(t *testing.T) {
	logged := recordText(support.CaptureLog(t))
	root := t.TempDir()
	service := serveReplaceService(t, root, "0.0.6", "0.0.7")
	sidecars := replaceSidecars(t, root, service)
	owner := support.NewSidecarRecorder(t, "/replace")
	if err := owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	owner.Next(t)
	if got := sidecars.Outdated(); len(got) != 1 || got[0].Installed == nil || *got[0].Installed != "0.0.7" || got[0].Running == nil || *got[0].Running != "0.0.6" {
		t.Fatalf("outdated before the replacement: %+v", got)
	}
	if err := sidecars.Replace(context.Background(), "fixture-service"); err != nil {
		t.Fatal(err)
	}
	// The surface that sent to the sidecar receives the connection notice of the new service.
	notice := owner.Next(t)
	var event map[string]any
	if err := json.Unmarshal(notice.Body, &event); err != nil || event["event"] != "connection" || event["connected"] != true {
		t.Fatalf("the notice after the replacement is %s (%v)", notice.Body, err)
	}
	<-service.second
	if got := sidecars.Outdated(); len(got) != 0 {
		t.Fatalf("outdated after the replacement: %+v", got)
	}
	if got := service.received(); !slices.Equal(got, []string{"hello", "", "close-owner", "shutdown"}) {
		t.Fatalf("the old service received %v", got)
	}
	if want := "sidecar fixture-service: service 0.0.6 replaced by 0.0.7"; !strings.Contains(logged.String(), want) {
		t.Fatalf("the log has no %q: %q", want, logged.String())
	}
}

// contract: sidecars-transport.replace.refuses-a-service-that-is-not-outdated
func TestAServiceThatIsNotOutdatedIsNotReplaced(t *testing.T) {
	root := t.TempDir()
	service := serveReplaceService(t, root, "0.0.7", "0.0.7")
	sidecars := replaceSidecars(t, root, service)
	if err := sidecars.Replace(context.Background(), "fixture-service"); err == nil || !strings.Contains(err.Error(), "fixture-service") {
		t.Fatalf("replace without a running service: %v", err)
	}
	owner := support.NewSidecarRecorder(t, "/replace")
	if err := owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	owner.Next(t)
	if err := sidecars.Replace(context.Background(), "fixture-service"); err == nil || !strings.Contains(err.Error(), "fixture-service") {
		t.Fatalf("replace of the installed version: %v", err)
	}
	if got := service.received(); !slices.Equal(got, []string{"hello", ""}) {
		t.Fatalf("the service received %v after the refused replacements", got)
	}
}

// contract: sidecars-transport.replace.ends-a-service-of-an-undeclared-sidecar
func TestAServiceOfAnUndeclaredSidecarIsEnded(t *testing.T) {
	logged := recordText(support.CaptureLog(t))
	root := t.TempDir()
	service := serveReplaceService(t, root, "0.0.7", "0.0.7")
	sidecars := replaceSidecars(t, root, service)
	owner := support.NewSidecarRecorder(t, "/replace")
	if err := owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	owner.Next(t)
	if err := sidecars.Declare(nil); err != nil {
		t.Fatal(err)
	}
	got, _ := json.Marshal(sidecars.Outdated())
	if want := `[{"sidecar":"fixture-service","running":"0.0.7","installed":null,"sessions":1,"surfaces":["surface-1"]}]`; string(got) != want {
		t.Fatalf("outdated of the undeclared sidecar = %s, want %s", got, want)
	}
	if err := sidecars.Replace(context.Background(), "fixture-service"); err != nil {
		t.Fatal(err)
	}
	notice := owner.Next(t)
	var event map[string]any
	if err := json.Unmarshal(notice.Body, &event); err != nil || event["event"] != "connection" || event["connected"] != false {
		t.Fatalf("the notice after the end is %s (%v)", notice.Body, err)
	}
	if reason, _ := event["reason"].(string); !strings.Contains(reason, "sidecar fixture-service is not declared") {
		t.Fatalf("the notice reason is %q", reason)
	}
	if got := sidecars.Outdated(); len(got) != 0 {
		t.Fatalf("outdated after the end: %+v", got)
	}
	if got := service.received(); !slices.Equal(got, []string{"hello", "", "close-owner", "shutdown"}) {
		t.Fatalf("the service received %v", got)
	}
	if _, err := os.Stat(filepath.Join(service.folder, "installed.pid")); !errors.Is(err, os.ErrNotExist) {
		t.Fatalf("the host started an executable for the undeclared sidecar: %v", err)
	}
	if want := "sidecar fixture-service: service 0.0.7 ended; the sidecar is not declared"; !strings.Contains(logged.String(), want) {
		t.Fatalf("the log has no %q: %q", want, logged.String())
	}
	if strings.Contains(logged.String(), "restart failed") {
		t.Fatalf("the end of the undeclared service was logged as a failed restart: %q", logged.String())
	}
}

// contract: sidecars-transport.replace.runs-when-sessions-reach-zero
func TestAnOutdatedServiceIsReplacedWhenItsSessionsEnd(t *testing.T) {
	root := t.TempDir()
	service := serveReplaceService(t, root, "0.0.6", "0.0.7")
	sidecars := replaceSidecars(t, root, service)
	owner := support.NewSidecarRecorder(t, "/replace")
	if err := owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	owner.Next(t)
	if _, err := sidecars.Retain([]host.RetainedSurface{}); err != nil {
		t.Fatal(err)
	}
	<-service.second
	if got := service.received(); len(got) < 4 || got[len(got)-2] != "close-owner" || got[len(got)-1] != "shutdown" {
		t.Fatalf("the old service received %v", got)
	}
}

// requireNoReplacement checks that the service keeps running after the calls that may replace it returned: each such call
// records the replacement that it decides before it returns, and a replacement sends close-owner only after that record, so no
// record and no close-owner mean that no replacement runs.
func requireNoReplacement(t *testing.T, service *replaceService, sidecars *host.Sidecars) {
	t.Helper()
	if replacing := sidecars.Replacing(); len(replacing) != 0 {
		t.Fatalf("the host replaces %v", replacing)
	}
	if got := service.received(); slices.Contains(got, "close-owner") || slices.Contains(got, "shutdown") {
		t.Fatalf("the service with a session that a layout holds received %v", got)
	}
}

// contract: sidecars-transport.replace.keeps-a-service-that-a-layout-holds
func TestAnOutdatedServiceKeepsASurfaceThatALayoutHolds(t *testing.T) {
	root := t.TempDir()
	service := serveReplaceService(t, root, "0.0.6", "0.0.7")
	sidecars := replaceSidecars(t, root, service)
	layout := []host.RetainedSurface{
		{Surface: "surface-1", Root: "/replace", Plugin: "probe"},
		{Surface: "space-b/left/probe.section", Root: "/replace", Plugin: "probe"},
	}
	if _, err := sidecars.Retain(layout); err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/replace")
	if err := owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	owner.Next(t)
	sidecars.Close("surface-1")
	// The hidden section has not sent in this process, so only the layout says that its session is recoverable.
	layout = layout[1:]
	if _, err := sidecars.Retain(layout); err != nil {
		t.Fatal(err)
	}
	// A close of any other surface asks for the replacement as well.
	sidecars.NativeViewRemoved("tab-of-another-plugin")
	requireNoReplacement(t, service, sidecars)
	got := sidecars.Outdated()
	if len(got) != 1 || got[0].Sessions != 1 {
		t.Fatalf("outdated with a section that a layout holds: %+v", got)
	}
	// A layout surface leaves the count and the service is replaced.
	if _, err := sidecars.Retain([]host.RetainedSurface{}); err != nil {
		t.Fatal(err)
	}
	<-service.second
	if got := service.received(); len(got) < 4 || got[len(got)-2] != "close-owner" || got[len(got)-1] != "shutdown" {
		t.Fatalf("the old service received %v", got)
	}
}

// contract: sidecars-transport.replace.counts-the-surfaces-of-a-removed-plugin
func TestTheRemovalOfThePluginOfAServiceKeepsTheSessionsOfItsLayoutSurfaces(t *testing.T) {
	root := t.TempDir()
	service := serveReplaceService(t, root, "0.0.7", "0.0.7")
	sidecars := replaceSidecars(t, root, service)
	layout := []host.RetainedSurface{{Surface: "space-b/left/probe.section", Root: "/replace", Plugin: "probe"}}
	if _, err := sidecars.Retain(layout); err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/replace")
	if err := owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	owner.Next(t)
	sidecars.Close("surface-1")
	// The removal of probe leaves the sidecar undeclared, and the layouts still hold the section of probe, whose session the service
	// may hold.
	if err := sidecars.Declare(nil); err != nil {
		t.Fatal(err)
	}
	if _, err := sidecars.Retain(layout); err != nil {
		t.Fatal(err)
	}
	requireNoReplacement(t, service, sidecars)
	got, _ := json.Marshal(sidecars.Outdated())
	if want := `[{"sidecar":"fixture-service","running":"0.0.7","installed":null,"sessions":1,"surfaces":["space-b/left/probe.section"]}]`; string(got) != want {
		t.Fatalf("outdated after the removal = %s, want %s", got, want)
	}
}

// contract: sidecars-transport.replace.counts-the-surfaces-of-the-plugins-of-the-sidecar
func TestALayoutSurfaceOfAnotherPluginDoesNotHoldAnOutdatedService(t *testing.T) {
	root := t.TempDir()
	service := serveReplaceService(t, root, "0.0.6", "0.0.7")
	sidecars := replaceSidecars(t, root, service)
	if _, err := sidecars.Retain([]host.RetainedSurface{{Surface: "tab-other", Root: "/replace", Plugin: "other"}}); err != nil {
		t.Fatal(err)
	}
	<-service.second
	if got := service.received(); len(got) < 3 || got[len(got)-2] != "close-owner" || got[len(got)-1] != "shutdown" {
		t.Fatalf("the old service received %v", got)
	}
}

// contract: sidecars-transport.replace.waits-for-the-first-layout-list
func TestAnOutdatedServiceWaitsForTheFirstLayoutList(t *testing.T) {
	root := t.TempDir()
	service := serveReplaceService(t, root, "0.0.6", "0.0.7")
	sidecars := replaceSidecars(t, root, service)
	owner := support.NewSidecarRecorder(t, "/replace")
	if err := owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	owner.Next(t)
	sidecars.Close("surface-1")
	// The close decided before it returned, and it records each replacement that it decides.
	if replacing := sidecars.Replacing(); len(replacing) != 0 {
		t.Fatalf("the host replaces %v before the first layout list", replacing)
	}
	if got := service.received(); slices.Contains(got, "close-owner") || slices.Contains(got, "shutdown") {
		t.Fatalf("the service before the first layout list received %v", got)
	}
}

// contract: sidecars-transport.replace.waits-for-the-end-of-the-service-process
func TestAReplacedServiceStartsAfterTheEndOfItsProcess(t *testing.T) {
	root := t.TempDir()
	service := serveReplaceService(t, root, "0.0.6", "0.0.7")
	service.endsAfter = 300 * time.Millisecond
	sidecars := replaceSidecars(t, root, service)
	owner := support.NewSidecarRecorder(t, "/replace")
	if err := owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	owner.Next(t)
	if err := sidecars.Replace(context.Background(), "fixture-service"); err != nil {
		t.Fatal(err)
	}
	<-service.second
	service.ended.Wait()
	if !service.secondAt.After(service.endedAt) {
		t.Fatalf("the installed service started %v before its predecessor was ended at %v", service.endedAt.Sub(service.secondAt), service.endedAt)
	}
}

// contract: sidecars-transport.hello.client-is-the-configuration-directory
func TestTheHelloCarriesTheConfigurationDirectoryAsClient(t *testing.T) {
	root := t.TempDir()
	socketDirectory := support.SocketParent(t)
	socket := filepath.Join(socketDirectory, "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	writeHarnessEndpoint(t, root, socket)
	hello := make(chan map[string]any, 1)
	go func() {
		connection, err := listener.Accept()
		if err != nil {
			return
		}
		defer connection.Close()
		reader := bufio.NewReader(connection)
		for {
			line, err := reader.ReadBytes('\n')
			if err != nil {
				return
			}
			var request map[string]any
			if json.Unmarshal(line, &request) != nil {
				return
			}
			if request["operation"] == "hello" {
				hello <- request
				io.WriteString(connection, `{"operation":"hello","protocol":1,"ok":true}`+"\n")
				continue
			}
			connection.Write(line)
		}
	}()
	sidecars, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	defer sidecars.Stop()
	owner := support.NewSidecarRecorder(t, "/client")
	if err := owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	// The configuration directory is the host-resolved one, with symlinks resolved (docs/spec/performance-trace.md).
	resolved, err := filepath.EvalSymlinks(root)
	if err != nil {
		t.Fatal(err)
	}
	if got := (<-hello)["client"]; got != resolved {
		t.Fatalf("client %v, want the configuration directory %s", got, resolved)
	}
}

// contract: sidecars-transport.hello.silence-keeps-the-connection
// The host reads a connection without a deadline: a service may stay silent after its hello answer, and what it sends then arrives.
func TestAPersistentConnectionHasNoDeadlineAfterItsHello(t *testing.T) {
	root := t.TempDir()
	socketDirectory := support.SocketParent(t)
	socket := filepath.Join(socketDirectory, "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	writeHarnessEndpoint(t, root, socket)
	// The service holds each echo until the test ends its silence.
	silence := make(chan struct{})
	go func() {
		connection, err := listener.Accept()
		if err != nil {
			return
		}
		defer connection.Close()
		reader := bufio.NewReader(connection)
		for {
			line, err := reader.ReadBytes('\n')
			if err != nil {
				return
			}
			var request map[string]any
			if json.Unmarshal(line, &request) != nil {
				return
			}
			if request["operation"] == "hello" {
				io.WriteString(connection, `{"operation":"hello","protocol":1,"ok":true}`+"\n")
				continue
			}
			<-silence
			connection.Write(line)
		}
	}()
	sidecars, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	defer sidecars.Stop()
	owner := support.NewSidecarRecorder(t, "/silence")
	if err := owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	if early, ok := owner.Pending(); ok {
		t.Fatalf("a message %+v arrived while the service was silent", early)
	}
	close(silence)
	owner.Next(t)
}

// contract: sidecars-transport.stop.leaves-the-close-of-a-replacement-to-the-replacement
func TestAStopLeavesTheCloseOfAReplacementToTheReplacement(t *testing.T) {
	root := t.TempDir()
	service := serveReplaceService(t, root, "0.0.6", "0.0.7")
	service.hold = make(chan struct{})
	service.closeOwner = make(chan struct{}, 4)
	service.firstEnded = make(chan struct{})
	sidecars := replaceSidecars(t, root, service)
	owner := support.NewSidecarRecorder(t, "/replace")
	if err := owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	owner.Next(t)
	replaced := make(chan error, 1)
	go func() { replaced <- sidecars.Replace(context.Background(), "fixture-service") }()
	// The replacement has sent its close-owner when the service has read it, and the service holds the answer.
	<-service.closeOwner
	// The sends of a surface fill the write queue of the service, which holds its answer, until the host refuses one for the full
	// queue; the service answers each of them after its answer to close-owner. A stop that begins later finds the queue full, as a stop
	// that the scheduler delays behind the sends does.
	for {
		err := owner.Send(sidecars, "fixture-service", "surface-2", json.RawMessage(`{"operation":"open"}`))
		if err == nil {
			continue
		}
		if !strings.Contains(err.Error(), "is not keeping up") {
			t.Fatalf("a send to the held service failed: %v", err)
		}
		break
	}
	stopped := make(chan struct{})
	go func() {
		sidecars.Stop()
		close(stopped)
	}()
	// The stop has begun when the host refuses a send because the sidecars are stopped.
	for {
		err := owner.Send(sidecars, "fixture-service", "surface-2", json.RawMessage(`{"operation":"open"}`))
		if err != nil && strings.Contains(err.Error(), "sidecars are stopped") {
			break
		}
		if err != nil && !strings.Contains(err.Error(), "is not keeping up") {
			t.Fatalf("a send while the stop begins failed: %v", err)
		}
		runtime.Gosched()
	}
	close(service.hold)
	<-stopped
	// The stop ends the connection: the replacement succeeds when its shutdown was answered first, and fails otherwise. The
	// connection ends without a second close-owner.
	if err := <-replaced; err != nil {
		t.Logf("the replacement ended with: %v", err)
	}
	// The service reads every line of the connection until it ends, so after the end it has read each close-owner that any stop
	// could have sent.
	<-service.firstEnded
	closes := 0
	for _, operation := range service.received() {
		if operation == "close-owner" {
			closes++
		}
	}
	if closes != 1 {
		t.Fatalf("the service received %d close-owner requests: %v", closes, service.received())
	}
}

// The quit stop ends the connection of a persistent service and sends it no close-owner and no shutdown, so the service keeps
// its sessions for the application that starts next (docs/spec/persistent-services.md#service-transport).
// contract: sidecars-transport.stop.keeps-the-sessions-of-a-persistent-service
func TestTheQuitStopKeepsTheSessionsOfAPersistentService(t *testing.T) {
	root := t.TempDir()
	service := serveReplaceService(t, root, "0.0.7", "0.0.7")
	service.firstEnded = make(chan struct{})
	sidecars := replaceSidecars(t, root, service)
	owner := support.NewSidecarRecorder(t, "/replace")
	if err := owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	owner.Next(t)
	ended := make(chan struct{})
	if !sidecars.QuitStop(func() { close(ended) }) {
		// A stop that waits for an answer of the service does not end, and the check stops at the limit of its runner.
		<-ended
	}
	// The connection ends, which is the only thing that the service learns, and the sessions of the service stay.
	<-service.firstEnded
	for _, operation := range service.received() {
		if operation == "close-owner" || operation == "shutdown" {
			t.Fatalf("the quit stop sent to the service: %v", service.received())
		}
	}
	// The stop of the exit after the quit stop does nothing more to the service.
	sidecars.Stop()
	for _, operation := range service.received() {
		if operation == "close-owner" || operation == "shutdown" {
			t.Fatalf("the stop after the quit stop sent to the service: %v", service.received())
		}
	}
}

// eventsService is the name of the service of the event check; the process shares the writer of the records, so the events of the
// services of the other checks are told apart by the name.
const eventsService = "fixture-events-service"

// contract: sidecars-transport.persistent.connection-events
func TestPersistentConnectionsAreRecordedAsEvents(t *testing.T) {
	root := t.TempDir()
	socketDirectory := support.SocketParent(t)
	socket := filepath.Join(socketDirectory, "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	writeHarnessEndpoint(t, root, socket)
	config := t.TempDir()
	log := support.StartWriter(t, config)

	// The first connection answers one request and closes; the second stays open.
	serverDone := make(chan struct{})
	go func() {
		defer close(serverDone)
		for index := 0; index < 2; index++ {
			connection, err := listener.Accept()
			if err != nil {
				return
			}
			keepOpen := index == 1
			go func() {
				defer connection.Close()
				reader := bufio.NewReader(connection)
				if _, err := reader.ReadBytes('\n'); err != nil {
					return
				}
				if _, err := io.WriteString(connection, `{"operation":"hello","protocol":1,"ok":true}`+"\n"); err != nil {
					return
				}
				for {
					line, err := reader.ReadBytes('\n')
					if err != nil {
						return
					}
					if _, err := connection.Write(line); err != nil {
						return
					}
					if !keepOpen {
						return
					}
				}
			}()
		}
	}()

	sidecars, err := NewSidecars([]SidecarDeclaration{{Name: eventsService, Folder: t.TempDir(),
		Data: []byte(`{"executable":"service","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}`)}}, root)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _, _ = host.PerformanceCommand(map[string]any{"action": "off"}) })
	if _, err := host.PerformanceCommand(map[string]any{"action": "on"}); err != nil {
		t.Fatal(err)
	}
	// The sampler that the switch started stores its first sample at once; the check starts after it, so that a sample of the
	// sampler that read the processes before the stop cannot be stored after it.
	waitForFirstSample(t)
	owner := support.NewSidecarRecorder(t, "/only")
	if err := owner.Send(sidecars, eventsService, "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	owner.Next(t) // the echo
	owner.Next(t) // the notice of the reconnection
	// The sampler names the service while it is connected and not after the connection ended.
	sampledService := func() int {
		host.PerformanceSample()
		if err := log.Flush(); err != nil {
			t.Fatal(err)
		}
		count := 0
		for _, event := range support.ReadEvents(t, support.EventLogPath(t, config)) {
			if event["event"] == "host.sampler.memory" && event["fields"].(map[string]any)["name"] == eventsService {
				count++
			}
		}
		return count
	}
	connected := sampledService()
	sidecars.Stop()
	// The stop ends after the reader handled the end of the connection, so its disconnect is recorded when Stop returns.
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	stopped := 0
	for _, event := range support.ReadEvents(t, support.EventLogPath(t, config)) {
		if fields, ok := event["fields"].(map[string]any); ok && event["event"] == "host.sidecar.disconnect" && fields["name"] == eventsService && fields["stopping"] == true {
			stopped++
		}
	}
	if stopped != 1 {
		t.Fatalf("disconnects of the stop recorded when Stop returned: %d, want 1", stopped)
	}
	if ended := sampledService(); connected == 0 || ended != connected {
		t.Fatalf("samples of the service: %d while connected, %d after the connection ended", connected, ended)
	}
	listener.Close()
	<-serverDone
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	var seen []string
	for _, event := range support.ReadEvents(t, support.EventLogPath(t, config)) {
		name, _ := event["event"].(string)
		if name != "host.sidecar.connect" && name != "host.sidecar.disconnect" {
			continue
		}
		fields := event["fields"].(map[string]any)
		if fields["name"] != eventsService {
			continue
		}
		seen = append(seen, fmt.Sprintf("%s %v", name, fields["stopping"]))
	}
	want := []string{"host.sidecar.connect <nil>", "host.sidecar.disconnect false", "host.sidecar.connect <nil>", "host.sidecar.disconnect true"}
	if strings.Join(seen, "|") != strings.Join(want, "|") {
		t.Fatalf("connection events = %q, want %q", seen, want)
	}
}

// contract: sidecars.lifetime.first-output-after-spawn-is-recorded
func TestPersistentSpawnedServiceFirstAnswerAfterSpawnIsRecorded(t *testing.T) {
	config := t.TempDir()
	folder := t.TempDir()
	socket := filepath.Join(support.SocketParent(t), "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	// The service that the host spawns prints its endpoint and records its process id; the listener of this check serves it.
	// It stays alive until the check ends, so the host does not treat it as a stale endpoint (ServiceProcessExists).
	pidPath := filepath.Join(folder, "pid")
	support.Fixture(t, folder, "service", "record-pid "+pidPath+"\nendpoint "+socket+" harness-token\nsleep 600\n")
	// The spawned service is ended by this check when the check ends, whatever its result.
	t.Cleanup(func() {
		data, err := os.ReadFile(pidPath)
		if err != nil {
			return
		}
		if pid, err := strconv.Atoi(strings.TrimSpace(string(data))); err == nil {
			if remaining, err := os.FindProcess(pid); err == nil {
				_ = remaining.Kill()
			}
		}
	})
	served := make(chan struct{})
	go func() {
		defer close(served)
		connection, err := listener.Accept()
		if err != nil {
			return
		}
		defer connection.Close()
		reader := bufio.NewReader(connection)
		if _, err := reader.ReadBytes('\n'); err != nil {
			return
		}
		if _, err := io.WriteString(connection, `{"operation":"hello","protocol":1,"ok":true}`+"\n"); err != nil {
			return
		}
		for {
			line, err := reader.ReadBytes('\n')
			if err != nil {
				return
			}
			if _, err := connection.Write(line); err != nil {
				return
			}
		}
	}()
	log := support.StartWriter(t, config)
	sidecars, err := NewSidecars(support.HarnessDeclarations(folder), config)
	if err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/only")
	if err := owner.Send(sidecars, "fixture-service", "s1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	owner.Next(t)
	sidecars.Stop()
	listener.Close()
	<-served
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(filepath.Join(folder, "pid"))
	if err != nil {
		t.Fatal(err)
	}
	pid, err := strconv.Atoi(strings.TrimSpace(string(data)))
	if err != nil {
		t.Fatal(err)
	}
	var first map[string]any
	for _, event := range support.ReadEvents(t, support.EventLogPath(t, config)) {
		if event["event"] == "host.sidecar.first_output" {
			first = event
		}
	}
	if first == nil {
		t.Fatal("the first answer after the spawn of the service was not recorded")
	}
	fields, _ := first["fields"].(map[string]any)
	if first["level"] != "info" || fields["name"] != "fixture-service" || fields["pid"] != float64(pid) {
		t.Fatalf("first output event = %v", first)
	}
	if ms, ok := fields["ms"].(float64); !ok || ms < 0 {
		t.Fatalf("ms = %v, want a number of milliseconds from the spawn", fields["ms"])
	}
}

// requireConnectionNotice waits for the next sidecar message of owner and checks that it is the connection notice of surface
// with connected and, for a failed connection, reason.
func requireConnectionNotice(t *testing.T, owner *support.SidecarRecorder, surface string, connected bool, reason string) {
	t.Helper()
	message := owner.Next(t)
	var notice map[string]any
	if err := json.Unmarshal(message.Body, &notice); err != nil {
		t.Fatalf("the notice of %s is not JSON: %v", message.Surface, err)
	}
	got, _ := notice["reason"].(string)
	if message.Surface != surface || notice["event"] != "connection" || notice["connected"] != connected || got != reason {
		t.Fatalf("notice of %s = %v, want the connection notice of %s with connected %v and reason %q", message.Surface, notice, surface, connected, reason)
	}
}

// deadProcessID is the process id of a process that has ended and has been reaped.
func deadProcessID(t *testing.T) int {
	t.Helper()
	command := exec.Command("/usr/bin/true")
	if err := command.Run(); err != nil {
		t.Fatal(err)
	}
	return command.Process.Pid
}

// The restart limit counts the failures of a persistent service (docs/spec/persistent-services.md#service-transport): three
// failed starts that sends ran and the end of the service process that a revival finds are four failures, and a revival
// that reattaches the live service counts none. The fourth failure stops the restarts before the revival spawns; a
// refused send gets the connection notice, and the open of a surface of a dependent plugin clears the stop.
// contract: sidecars.restart.persistent-service-end-stops-before-the-spawn, sidecars.restart.persistent-refused-send-gets-the-connection-notice
func TestPersistentServiceEndStopsTheRestartsBeforeTheSpawn(t *testing.T) {
	log := support.UseEventLog(t)
	support.TraceOn(t)
	root := t.TempDir()
	folder := t.TempDir()
	runs := filepath.Join(folder, "runs")
	support.Fixture(t, folder, "service", "append "+runs+" run\nexit 0\n")
	declarations := support.HarnessDeclarations(folder)
	declarations[0].Dependents = []string{"plugin-a"}
	sidecars, err := NewSidecars(declarations, root)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(sidecars.Stop)
	clock := &restartClock{}
	sidecars.Now = clock.read
	owner := support.NewSidecarRecorder(t, "/only")
	send := func(surface string, offset time.Duration) error {
		clock.set(offset)
		return owner.Send(sidecars, "fixture-service", surface, json.RawMessage(`{"operation":"open"}`))
	}
	countRuns := func() int {
		data, err := os.ReadFile(runs)
		if err != nil && !os.IsNotExist(err) {
			t.Fatal(err)
		}
		return strings.Count(string(data), "run\n")
	}
	exited := "sidecar fixture-service: service exited before endpoint"
	for _, offset := range []time.Duration{0, 10 * time.Second, 20 * time.Second} {
		if err := send("surface-1", offset); err == nil || err.Error() != exited {
			t.Fatalf("send at %v = %v, want %q", offset, err, exited)
		}
	}

	// A live service: its first connection echoes one request and ends, and the second ends when cut is closed.
	socket := filepath.Join(support.SocketParent(t), "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { listener.Close() })
	writeHarnessEndpoint(t, root, socket)
	cut := make(chan struct{})
	go func() {
		for index := 0; index < 2; index++ {
			connection, err := listener.Accept()
			if err != nil {
				return
			}
			go func() {
				defer connection.Close()
				reader := bufio.NewReader(connection)
				if _, err := reader.ReadBytes('\n'); err != nil {
					return
				}
				if _, err := io.WriteString(connection, `{"operation":"hello","protocol":1,"ok":true}`+"\n"); err != nil {
					return
				}
				if index == 1 {
					<-cut
					return
				}
				line, err := reader.ReadBytes('\n')
				if err != nil {
					return
				}
				_, _ = connection.Write(line)
			}()
		}
	}()
	if err := send("surface-1", 30*time.Second); err != nil {
		t.Fatalf("send to the live service: %v", err)
	}
	owner.Next(t) // the echo of the open request
	// The first connection ended and the revival reattached the live service: no failure is counted.
	requireConnectionNotice(t, owner, "surface-1", true, "")

	// The service process ends: its endpoint names a process that no longer exists. The revival counts the fourth failure
	// and stops before it spawns the service.
	service := filepath.Join(root, "services", "service")
	endpoint, err := json.Marshal(map[string]any{"protocol": 1, "pid": deadProcessID(t), "socket": socket, "token": "harness-token"})
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(service, "endpoint.json"), endpoint, 0o600); err != nil {
		t.Fatal(err)
	}
	clock.set(40 * time.Second)
	close(cut)
	requireConnectionNotice(t, owner, "surface-1", false, "restart limit")
	if got := countRuns(); got != 3 {
		t.Fatalf("the service was spawned %d times, want 3: the stopped revival spawned it", got)
	}

	// While the service is stopped, a send is refused with the connection notice and no sidecar-failure.
	if err := send("surface-1", 50*time.Second); err == nil || err.Error() != "sidecar fixture-service: restart limit" {
		t.Fatalf("send while stopped = %v, want the restart limit refusal", err)
	}
	requireConnectionNotice(t, owner, "surface-1", false, "restart limit")
	if failure, ok := owner.PendingFailure(); ok {
		t.Fatalf("the refused send delivered a sidecar failure: %+v", failure)
	}
	if got := countRuns(); got != 3 {
		t.Fatalf("the refused send spawned the service: %d runs", got)
	}

	// The open of a surface of a plugin that lists the sidecar clears the stop: the next send runs the creation path.
	sidecars.SurfaceOpened("plugin-a", "surface-2")
	if err := send("surface-2", 60*time.Second); err == nil || err.Error() != exited {
		t.Fatalf("send after the reset = %v, want %q", err, exited)
	}
	if got := countRuns(); got != 4 {
		t.Fatalf("the send after the reset spawned the service %d times in all, want 4", got)
	}

	sidecars.Stop()
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	events := readEventLog(t, log.Path())
	text := support.TextOf(events)
	if count := strings.Count(text, "error host sidecar fixture-service: restart limit: 4 failures within 300 s\n"); count != 1 {
		t.Fatalf("the log has %d restart-limit lines: %q", count, text)
	}
	if !strings.Contains(text, "error host sidecar fixture-service: restart limit: request for surface-1 refused\n") {
		t.Fatalf("the log has no refusal line: %q", text)
	}
	stops, resets := 0, 0
	for _, event := range events {
		switch event["event"] {
		case "host.sidecar.restart-limit":
			stops++
			if event["level"] != "error" || event["fields"].(map[string]any)["sidecar"] != "fixture-service" {
				t.Fatalf("restart-limit event = %v", event)
			}
		case "host.trace.sidecar.restart-reset":
			resets++
			if fields := event["fields"].(map[string]any); fields["sidecar"] != "fixture-service" || fields["surface"] != "surface-2" {
				t.Fatalf("restart-reset event = %v", event)
			}
		}
	}
	if stops != 1 || resets != 1 {
		t.Fatalf("restart-limit events = %d, restart-reset events = %d; want 1 and 1", stops, resets)
	}
}

// A connection that the reader ends for a protocol violation is a failure of the persistent service, so the fourth
// violation within 300 seconds stops the restarts (docs/spec/persistent-services.md#service-transport).
// contract: sidecars.restart.persistent-violation-counts
func TestPersistentProtocolViolationsStopTheRestarts(t *testing.T) {
	root := t.TempDir()
	socket := filepath.Join(support.SocketParent(t), "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { listener.Close() })
	writeHarnessEndpoint(t, root, socket)
	var connections sync.WaitGroup
	t.Cleanup(connections.Wait)
	accepted := make(chan struct{}, 8)
	go func() {
		for {
			connection, err := listener.Accept()
			if err != nil {
				return
			}
			accepted <- struct{}{}
			connections.Add(1)
			go func() {
				defer connections.Done()
				defer connection.Close()
				reader := bufio.NewReader(connection)
				if _, err := reader.ReadBytes('\n'); err != nil {
					return
				}
				if _, err := io.WriteString(connection, `{"operation":"hello","protocol":1,"ok":true}`+"\n"); err != nil {
					return
				}
				if _, err := reader.ReadBytes('\n'); err != nil {
					return
				}
				if _, err := io.WriteString(connection, "not json\n"); err != nil {
					return
				}
				_, _ = io.Copy(io.Discard, reader)
			}()
		}
	}()
	sidecars, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(sidecars.Stop)
	clock := &restartClock{}
	sidecars.Now = clock.read
	owner := support.NewSidecarRecorder(t, "/only")
	for _, offset := range []time.Duration{0, 10 * time.Second, 20 * time.Second, 30 * time.Second} {
		clock.set(offset)
		if err := owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
			t.Fatalf("send at %v: %v", offset, err)
		}
		failure := owner.Failure(t)
		if !strings.HasPrefix(failure.Reason, "invalid message: ") {
			t.Fatalf("failure at %v = %+v", offset, failure)
		}
	}
	clock.set(40 * time.Second)
	err = owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`))
	if err == nil || err.Error() != "sidecar fixture-service: restart limit" {
		t.Fatalf("send at 40s = %v, want the restart limit refusal", err)
	}
	if got := len(accepted); got != 4 {
		t.Fatalf("the host connected %d times, want 4", got)
	}
}

// The reader of a persistent connection decodes a line once, the body of a message once and the member image of the body once, and
// dispatches the message by what it found: a message without an image costs two decodes and a message with an image three. The
// service echoes each line that the host sends, so each body comes back as a message of the surface.
// contract: sidecars-transport.persistent.decodes-a-line-once
func TestAPersistentLineIsDecodedOnceBeforeItsDispatch(t *testing.T) {
	// The replies are records: without a writer of this test the host holds them for the writer of the next test.
	support.StartWriter(t, t.TempDir())
	root := t.TempDir()
	socket := filepath.Join(support.SocketParent(t), "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	writeHarnessEndpoint(t, root, socket)
	serveHelloVersion(t, listener, nil)
	sidecars, err := NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	defer sidecars.Stop()
	owner := support.NewSidecarRecorder(t, "/decodes")
	// The first send connects; the decodes of its echo are not counted.
	if err := owner.Send(sidecars, "fixture-service", "surface", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	owner.Next(t)
	for _, item := range []struct {
		body    string
		decodes uint64
	}{
		{`{"operation":"output","data":"x"}`, 2},
		{`{"error":"failed"}`, 2},
		{`{"image":{"want":{"name":"terminal","generation":1}}}`, 3},
	} {
		before := host.MessageDecodes()
		if err := owner.Send(sidecars, "fixture-service", "surface", json.RawMessage(item.body)); err != nil {
			t.Fatal(err)
		}
		owner.Next(t)
		if got := host.MessageDecodes() - before; got != item.decodes {
			t.Errorf("the reader decoded the message of the body %s %d times, want %d: the line, the body and the member image once each", item.body, got, item.decodes)
		}
	}
}

// heldByFixture is the update of plugin probe to 0.3.0 that the service of fixture-service, which runs 0.0.6, holds.
func heldByFixture() sok.Held {
	running := "0.0.6"
	return sok.Held{Plugin: "probe", Version: "0.3.0", Sidecars: []sok.HeldSidecar{{Sidecar: "fixture-service", Planned: "0.0.8", Running: &running}},
		Error: "plugin probe 0.3.0: sidecar fixture-service 0.0.8 waits for the end of its running service 0.0.6"}
}

// contract: sidecars-transport.plugin-operation.reads-the-running-version-without-a-start
func TestTheRunningServicesAttachToALiveServiceAndStartNone(t *testing.T) {
	root := t.TempDir()
	service := serveReplaceService(t, root, "0.0.6", "0.0.7")
	sidecars := replaceSidecars(t, root, service)
	services, err := sidecars.RunningServices()
	if err != nil {
		t.Fatal(err)
	}
	if running := services["fixture-service"]; len(services) != 1 || running == nil || *running != "0.0.6" {
		t.Fatalf("the running services are %v", services)
	}
	if got := service.received(); !slices.Equal(got, []string{"hello"}) {
		t.Fatalf("the service received %v", got)
	}
	// A sidecar without a live service has none, and the attach starts no executable for it.
	empty := t.TempDir()
	unstarted := replaceSidecars(t, empty, &replaceService{folder: t.TempDir()})
	if services, err := unstarted.RunningServices(); err != nil || len(services) != 0 {
		t.Fatalf("the running services without an endpoint are %v, %v", services, err)
	}
	if _, err := os.Stat(filepath.Join(empty, "services", "service", "endpoint.json")); !os.IsNotExist(err) {
		t.Fatalf("the attach started a service: %v", err)
	}
}

// contract: sidecars-transport.plugin-operation.ends-the-holding-service-and-holds-its-start
func TestAPluginOperationEndsTheHoldingServiceAndStartsTheNextAfterIt(t *testing.T) {
	written, await := support.CaptureLogAwait(t)
	root := t.TempDir()
	service := serveReplaceService(t, root, "0.0.6", "0.0.8")
	sidecars := replaceSidecars(t, root, service)
	owner := support.NewSidecarRecorder(t, "/operation")
	if err := owner.Send(sidecars, "fixture-service", "surface-1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	owner.Next(t)
	held := heldByFixture()
	// Before the first list of the layouts the sessions of the service are not known, so the operation ends nothing.
	if services, holds := sidecars.HeldServices(held); !holds || services[0].Sessions != nil {
		t.Fatalf("the held services before the layouts are %+v, %v", services, holds)
	}
	want := "plugin probe: the sessions of sidecar fixture-service are not known"
	if err := sidecars.EndServices(context.Background(), held); err == nil || err.Error() != want {
		t.Fatalf("the end before the layouts returned %v, want %q", err, want)
	}
	if _, err := sidecars.Retain([]host.RetainedSurface{{Surface: "surface-1", Root: root, Plugin: "probe"}}); err != nil {
		t.Fatal(err)
	}
	if services, holds := sidecars.HeldServices(held); !holds || services[0].Sessions == nil || *services[0].Sessions != 1 {
		t.Fatalf("the held services after the layouts are %+v, %v", services, holds)
	}
	sidecars.BeginPluginOperation()
	if err := sidecars.EndServices(context.Background(), held); err != nil {
		t.Fatal(err)
	}
	if got := service.received(); !slices.Equal(got, []string{"hello", "", "retain", "close-owner", "shutdown"}) {
		t.Fatalf("the old service received %v", got)
	}
	// The reconnection waits for the end of the operation, so the installed service starts after it.
	await("sidecar fixture-service: the start waits for the end of the plugin operation")
	select {
	case <-service.second:
		t.Fatal("a service started during the plugin operation")
	default:
	}
	sidecars.EndPluginOperation()
	// The surface that sent to the sidecar receives the connection notice of the installed service.
	notice := owner.Next(t)
	var event map[string]any
	if err := json.Unmarshal(notice.Body, &event); err != nil || event["event"] != "connection" || event["connected"] != true {
		t.Fatalf("the notice after the end of the operation is %s (%v)", notice.Body, err)
	}
	text := written()
	if want := "sidecar fixture-service: service 0.0.6 ended for plugin probe 0.3.0"; !strings.Contains(text, want) {
		t.Fatalf("the log has no %q: %q", want, text)
	}
	if services, holds := sidecars.HeldServices(sok.Held{Plugin: "probe", Version: "0.3.0",
		Sidecars: []sok.HeldSidecar{{Sidecar: "fixture-service", Planned: "0.0.8"}}}); holds {
		t.Fatalf("the service of the planned version still holds: %+v", services)
	}
}

// outdatedEvents flushes log and returns the fields of each host.sidecar.outdated record of the event log in config.
func outdatedEvents(t *testing.T, log *host.EventLog, config string) []map[string]any {
	t.Helper()
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	paths, err := filepath.Glob(filepath.Join(config, "logs", "host-*.jsonl"))
	if err != nil || len(paths) == 0 {
		t.Fatalf("host event logs %v, %v", paths, err)
	}
	fields := []map[string]any{}
	for _, path := range paths {
		data, err := os.ReadFile(path)
		if err != nil {
			t.Fatal(err)
		}
		for _, line := range strings.Split(strings.TrimSuffix(string(data), "\n"), "\n") {
			var event map[string]any
			if err := json.Unmarshal([]byte(line), &event); err != nil {
				t.Fatalf("event log %s holds the line %q: %v", path, line, err)
			}
			if event["event"] == "host.sidecar.outdated" {
				fields = append(fields, event["fields"].(map[string]any))
			}
		}
	}
	return fields
}

// contract: sidecars-transport.hello.records-an-outdated-connection
func TestAnOutdatedServiceConnectionRecordsItsEvent(t *testing.T) {
	old := "0.0.6"
	cases := []struct {
		name    string
		version *string
		want    []map[string]any
	}{
		{"another version", &old, []map[string]any{{"name": "fixture-service", "running": old, "installed": "0.0.7"}}},
		{"no version", nil, []map[string]any{{"name": "fixture-service", "running": nil, "installed": "0.0.7"}}},
		{"the installed version", text("0.0.7"), []map[string]any{}},
	}
	for _, item := range cases {
		t.Run(item.name, func(t *testing.T) {
			root := t.TempDir()
			host.UseHostEventLog(nil)
			log, err := host.StartEventLog(support.EventLogOptions(filepath.Join(root, "logs")))
			if err != nil {
				t.Fatal(err)
			}
			support.StoreEveryLevel(t, log)
			host.UseHostEventLog(log)
			t.Cleanup(func() { host.UseHostEventLog(nil); log.Close() })
			socket := filepath.Join(support.SocketParent(t), "s.sock")
			listener, err := net.Listen("unix", socket)
			if err != nil {
				t.Fatal(err)
			}
			defer listener.Close()
			writeHarnessEndpoint(t, root, socket)
			serveHelloVersion(t, listener, item.version)
			declarations := support.HarnessDeclarations(t.TempDir())
			declarations[0].Version = "0.0.7"
			sidecars, err := NewSidecars(declarations, root)
			if err != nil {
				t.Fatal(err)
			}
			defer sidecars.Stop()
			owner := support.NewSidecarRecorder(t, "/outdated-event")
			if err := owner.Send(sidecars, "fixture-service", "surface", json.RawMessage(`{"operation":"open"}`)); err != nil {
				t.Fatal(err)
			}
			owner.Next(t)
			got, _ := json.Marshal(outdatedEvents(t, log, root))
			want, _ := json.Marshal(item.want)
			if string(got) != string(want) {
				t.Fatalf("host.sidecar.outdated fields = %s, want %s", got, want)
			}
		})
	}
}

// A service that the host started is the leader of a new session. So it does not receive the signals of the process group and the terminal of the application.
// The service writes its number to a file, prints the endpoint, and remains until the check ends it.
// contract: sidecars-transport.persistent.starts-in-new-session
func TestPersistentServiceStartsInANewSession(t *testing.T) {
	t.Setenv("SOKSAK_SIDECAR_DISPLAY_NAME", "inherited-value")
	executableDir := t.TempDir()
	socketDir := support.SocketParent(t)
	socket := filepath.Join(socketDir, "service.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	pidPath := filepath.Join(executableDir, "pid")
	environmentPath := filepath.Join(executableDir, "display-name")
	support.Fixture(t, executableDir, "service", "record-pid "+pidPath+"\nrecord-env SOKSAK_SIDECAR_DISPLAY_NAME "+environmentPath+"\nendpoint "+socket+" harness-token\nsleep 600\n")
	serverDone := make(chan error, 1)
	go func() {
		connection, err := listener.Accept()
		if err != nil {
			serverDone <- err
			return
		}
		defer connection.Close()
		reader := bufio.NewReader(connection)
		if _, err := reader.ReadBytes('\n'); err != nil {
			serverDone <- err
			return
		}
		if _, err := io.WriteString(connection, `{"operation":"hello","protocol":1,"ok":true}`+"\n"); err != nil {
			serverDone <- err
			return
		}
		line, err := reader.ReadBytes('\n')
		if err != nil {
			serverDone <- err
			return
		}
		if _, err := connection.Write(line); err != nil {
			serverDone <- err
			return
		}
		// The stop ends the connection and sends no close-owner (docs/spec/persistent-services.md#service-transport).
		if line, err := reader.ReadBytes('\n'); err != io.EOF {
			serverDone <- fmt.Errorf("the stop sent %q (%v) instead of ending the connection", line, err)
			return
		}
		serverDone <- nil
	}()
	sidecars, err := host.NewSidecars(support.HarnessDeclarations(executableDir), t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	owner := support.NewSidecarRecorder(t, "/session")
	if err := support.SendOpen(sidecars, owner); err != nil {
		t.Fatal(err)
	}
	if data, err := os.ReadFile(environmentPath); err != nil {
		t.Fatal(err)
	} else if string(data) != "inherited-value" {
		t.Fatalf("persistent child display-name environment = %q, want inherited value unchanged", data)
	}
	// The service wrote its number before it printed the endpoint.
	data, err := os.ReadFile(pidPath)
	if err != nil {
		t.Fatal(err)
	}
	pid, err := strconv.Atoi(strings.TrimSpace(string(data)))
	if err != nil {
		t.Fatal(err)
	}
	defer func() {
		if err := testplatform.KillProcess(pid); err != nil {
			t.Errorf("end the service %d: %v", pid, err)
		}
	}()
	session, err := testplatform.SessionOf(pid)
	if err != nil {
		t.Fatalf("session of the service %d: %v", pid, err)
	}
	if session != pid {
		own, _ := testplatform.SessionOf(0)
		t.Fatalf("the service %d is in session %d (the test is in session %d), want its own session", pid, session, own)
	}
	// The stop ends the connection at once, so the test takes the echo of the open before it stops.
	owner.Next(t)
	sidecars.Stop()
	if err := <-serverDone; err != nil {
		t.Fatal(err)
	}
}
