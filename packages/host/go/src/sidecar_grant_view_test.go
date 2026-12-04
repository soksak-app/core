package host

import (
	"encoding/json"
	"path/filepath"
	"testing"
)

// grantViewFixture mounts the view probe-surface of the plugin tty, whose grant reads the folder of setting assets through the
// running service, and sets the folder of the setting to folder.
func grantViewFixture(t *testing.T, folder string) (*Surfaces, *sidecar, uint64) {
	t.Helper()
	s, service, generation := answerViewFixture(t)
	config := t.TempDir()
	grantFixture(t, config, service.name, jsonString(t, folder))
	s.sidecars.configDir = config
	s.sidecars.declarations.Lock()
	s.sidecars.grants = map[string]bool{service.name: true}
	s.sidecars.declarations.Unlock()
	s.mu.Lock()
	s.surfacePlugins = map[string]string{"probe-surface": "tty"}
	s.mu.Unlock()
	return s, service, generation
}

// contract: sidecars.requests.sends-grant-root, sidecars.requests.refuses-grant-folder
func TestViewGrantRequestSendsTheSettingFolderAsRoot(t *testing.T) {
	folder := t.TempDir()
	s, service, generation := grantViewFixture(t, folder)
	grant := "assets"
	request := ViewSidecarSendRequest{Source: "probe-surface", Generation: generation, Sidecar: service.name, Surface: "probe-surface",
		Body: json.RawMessage(`{"operation":"list","path":"."}`), Grant: &grant}
	if _, err := s.answerViewSidecar(t.Context(), request); err != nil {
		t.Fatalf("grant request: %v", err)
	}
	var sent sidecarRequest
	if err := json.Unmarshal(receiveLine(t, service).bytes, &sent); err != nil {
		t.Fatal(err)
	}
	real, err := filepath.EvalSymlinks(folder)
	if err != nil {
		t.Fatal(err)
	}
	if sent.Root != real || !sent.Grant || sent.Surface != "probe-surface" {
		t.Fatalf("sent = %+v, want root %s with grant true", sent, real)
	}
	if root, known := s.sidecars.roots["probe-surface"]; known {
		t.Fatalf("the grant request recorded the session root %s", root)
	}
	undeclared := "nothere"
	request.Grant = &undeclared
	if _, err := s.answerViewSidecar(t.Context(), request); err == nil || err.Error() != "plugin tty grant nothere: not declared" {
		t.Fatalf("undeclared grant error = %v", err)
	}
}
