package host

import (
	"context"
	"encoding/json"
	"testing"
)

type grantSendOwner struct{}

func (grantSendOwner) ProjectRoot() string                  { return "/fixture/project" }
func (grantSendOwner) Emit(string, ...any)                  {}
func (grantSendOwner) DeliverSidecarMessage(SidecarMessage) {}

// grantSendFixture returns a running sidecar fixture-grant with the declaration data, and the process that holds its outbox.
func grantSendFixture(t *testing.T, data string) (*Sidecars, *sidecar) {
	t.Helper()
	declaration := SidecarDeclaration{Name: "fixture-grant", Folder: t.TempDir(), Version: "0.0.1", Data: []byte(data)}
	c, err := NewSidecars([]SidecarDeclaration{declaration}, t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	process := &sidecar{name: declaration.Name, outbox: make(chan queuedLine, 4),
		closeWaiters: map[string]chan error{}, listed: map[string]json.RawMessage{}, surfaces: map[string]bool{}}
	c.stopped = false
	c.running[process.name] = process
	return c, process
}

// contract: sidecars.requests.sends-grant-root
func TestGrantRequestSendsTheGrantedFolderAndKeepsNoSession(t *testing.T) {
	c, process := grantSendFixture(t, `{"executable":"grant","displayName":"soksak://sidecar/probe","protocol":1,"grant":true}`)
	folder := t.TempDir()
	if err := c.sendRootGuarded(context.Background(), grantSendOwner{}, "fixture-grant", "tab-1", folder, true, json.RawMessage(`{"operation":"list"}`), nil, nil); err != nil {
		t.Fatal(err)
	}
	var request sidecarRequest
	if err := json.Unmarshal(receiveLine(t, process).bytes, &request); err != nil {
		t.Fatal(err)
	}
	if request.Surface != "tab-1" || request.Root != folder || !request.Grant {
		t.Fatalf("request = %+v, want surface tab-1, root %s and grant true", request, folder)
	}
	if _, known := c.roots["tab-1"]; known || process.surfaces["tab-1"] || c.owners["tab-1"] != nil {
		t.Fatalf("a grant request kept a session: roots %v, surface %v, owner %v", c.roots, process.surfaces["tab-1"], c.owners["tab-1"])
	}
}

// contract: sidecars.requests.sends-grant-root
func TestProjectRequestKeepsItsSessionWithoutGrant(t *testing.T) {
	c, process := grantSendFixture(t, `{"executable":"grant","displayName":"soksak://sidecar/probe","protocol":1,"grant":true}`)
	if err := c.sendRootGuarded(context.Background(), grantSendOwner{}, "fixture-grant", "tab-1", "/fixture/project", false, json.RawMessage(`{}`), nil, nil); err != nil {
		t.Fatal(err)
	}
	var request sidecarRequest
	if err := json.Unmarshal(receiveLine(t, process).bytes, &request); err != nil {
		t.Fatal(err)
	}
	if request.Grant || c.roots["tab-1"] != "/fixture/project" || !process.surfaces["tab-1"] {
		t.Fatalf("project request: grant %v, root %q, surface %v", request.Grant, c.roots["tab-1"], process.surfaces["tab-1"])
	}
}

// contract: sidecars.requests.refuses-grant-folder
func TestGrantRequestToAnUndeclaredGrantSidecarIsRefused(t *testing.T) {
	c, _ := grantSendFixture(t, `{"executable":"grant","displayName":"soksak://sidecar/probe","protocol":1}`)
	err := c.sendRootGuarded(context.Background(), grantSendOwner{}, "fixture-grant", "tab-1", t.TempDir(), true, json.RawMessage(`{}`), nil, nil)
	if err == nil || err.Error() != "sidecar fixture-grant: does not serve folder grant requests" {
		t.Fatalf("error = %v", err)
	}
}
