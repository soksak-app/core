//go:build diagnostics && !dev

package sok

import (
	"encoding/json"
	"encoding/pem"
	"fmt"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"testing"
)

// contract: cli.diagnostics.capture-only-in-diagnostic-builds
func TestCaptureRequestIsADiagnosticCommand(t *testing.T) {
	if captureRequest == nil {
		t.Fatal("the diagnostic build has no capture request")
	}
	req, err := captureRequest("main")
	if err != nil {
		t.Fatal(err)
	}
	params, _ := json.Marshal(req.params)
	if req.method != "diagnostics.capture.still" || string(params) != `{"window":"main"}` {
		t.Fatalf("capture request = %s %s", req.method, params)
	}
}

// contract: cli.identity.build-identifier
func TestIdentityOfADiagnosticBuildWithoutTheDevTagIsTheReleaseIdentifier(t *testing.T) {
	// A 0.0.x release is a diagnostic build and reads the configuration folder of the installed application.
	if identifier := Identity(); identifier != ReleaseIdentifier {
		t.Fatalf("identity = %q, want %q", identifier, ReleaseIdentifier)
	}
}

// A diagnostic build trusts the registry authorities of a PEM file: a fetch of a server whose certificate that file holds reads it,
// and a file without a certificate is refused with its path.
// contract: host.arguments.registry-ca-in-diagnostic-builds
func TestADiagnosticBuildTrustsTheRegistryAuthoritiesOfAFile(t *testing.T) {
	server := httptest.NewTLSServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		fmt.Fprint(w, "index")
	}))
	defer server.Close()
	saved := DefaultFetcher.TLS
	t.Cleanup(func() { DefaultFetcher.TLS = saved })
	folder := t.TempDir()
	empty := filepath.Join(folder, "empty.pem")
	if err := os.WriteFile(empty, nil, 0o600); err != nil {
		t.Fatal(err)
	}
	if err := UseRegistryAuthorities(empty); err == nil || err.Error() != empty+": the file holds no certificate" {
		t.Fatalf("the authorities of a file without a certificate answered %v", err)
	}
	authority := filepath.Join(folder, "ca.pem")
	if err := os.WriteFile(authority, pem.EncodeToMemory(&pem.Block{Type: "CERTIFICATE", Bytes: server.Certificate().Raw}), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := UseRegistryAuthorities(authority); err != nil {
		t.Fatal(err)
	}
	if DefaultFetcher.TLS == saved || DefaultFetcher.TLS.RootCAs == nil {
		t.Fatalf("the registry authorities did not replace the trust of the fetcher: %#v", DefaultFetcher.TLS)
	}
	data, err := DefaultFetcher.Read(server.URL+"/index.json", DefaultFetcher.Index)
	if err != nil || string(data) != "index" {
		t.Fatalf("the fetch with the registry authorities answered %q, %v; want index", data, err)
	}
}
