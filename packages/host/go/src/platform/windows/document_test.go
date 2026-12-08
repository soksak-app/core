//go:build windows

package windows

import "testing"

// contract: platform.windows.core-root.stored-once
func TestTheCoreRootResolverIsStoredOnceAndTheImportMapIsKept(t *testing.T) {
	resolve := func(string, string) ([]byte, string, bool) { return nil, "", false }
	if err := (implementation{}).SetCoreRoot(resolve); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).SetCoreRoot(resolve); err == nil || err.Error() != "the core root resolver is already set" {
		t.Fatalf("second resolver: %v", err)
	}
	for _, text := range []string{`{"imports":{}}`, `{"imports":{"soksak":"soksak://core/soksak.js"}}`} {
		if err := (implementation{}).SetViewImportMap(text); err != nil {
			t.Fatal(err)
		}
	}
	coreRoot.Lock()
	defer coreRoot.Unlock()
	if _, _, found := coreRoot.resolve("plugin", "/a.js"); found {
		t.Fatal("the stored resolver is not the one that was set")
	}
	if coreRoot.importMap == nil || *coreRoot.importMap != `{"imports":{"soksak":"http://soksak.core.localhost/soksak.js"}}` {
		t.Fatalf("import map %v", coreRoot.importMap)
	}
}

// contract: platform.windows.document-address.at-its-local-host
func TestASoksakAddressIsGivenAtTheLocalHostOfItsOwner(t *testing.T) {
	for _, address := range []struct{ named, given string }{
		{"soksak://probe/ui/page.html", "http://soksak.probe.localhost/ui/page.html"},
		{"soksak://core/modules/a%20b.js?v=1#top", "http://soksak.core.localhost/modules/a%20b.js?v=1#top"},
		{"soksak://probe/.binary/0123", "http://soksak.probe.localhost/.binary/0123"},
		{"soksak://probe", "http://soksak.probe.localhost/"},
		{"https://example.test/a", "https://example.test/a"},
		{"file:///C:/pages/a.html", "file:///C:/pages/a.html"},
	} {
		if given := webAddress(address.named); given != address.given {
			t.Errorf("webAddress(%q) = %q, want %q", address.named, given, address.given)
		}
	}
}

// contract: platform.windows.document-address.owner-of-a-request
func TestTheOwnerOfARequestIsTheNameUnderItsLocalHost(t *testing.T) {
	for _, request := range []struct{ address, owner, path string }{
		{"http://soksak.core.localhost/start.json", "core", "/start.json"},
		{"http://soksak.probe.localhost/ui/page.html?v=1", "probe", "/ui/page.html"},
		{"http://soksak.probe.localhost", "probe", "/"},
		{"http://soksak.localhost/core/start.json", "", ""},
		{"http://probe.localhost/ui/page.html", "", ""},
		{"https://soksak.probe.localhost/ui/page.html", "", ""},
		{"soksak://probe/ui/page.html", "", ""},
	} {
		if owner, path := ownerOfRequest(request.address); owner != request.owner || path != request.path {
			t.Errorf("ownerOfRequest(%q) = %q, %q, want %q, %q", request.address, owner, path, request.owner, request.path)
		}
	}
}

// contract: platform.windows.view-import-map.at-the-local-hosts
func TestTheViewImportMapIsKeptAtTheLocalHosts(t *testing.T) {
	coreRoot.Lock()
	saved := coreRoot.importMap
	coreRoot.Unlock()
	t.Cleanup(func() {
		coreRoot.Lock()
		coreRoot.importMap = saved
		coreRoot.Unlock()
	})
	if err := (implementation{}).SetViewImportMap(`{"imports":{"soksak":"soksak://core/soksak.js","@soksak/shared/":"soksak://core/shared/"}}`); err != nil {
		t.Fatal(err)
	}
	coreRoot.Lock()
	kept := coreRoot.importMap
	coreRoot.Unlock()
	want := `{"imports":{"@soksak/shared/":"http://soksak.core.localhost/shared/","soksak":"http://soksak.core.localhost/soksak.js"}}`
	if kept == nil || *kept != want {
		t.Fatalf("import map %v, want %s", kept, want)
	}
	for _, refused := range []string{`[]`, `{"imports":{"soksak":1}}`, `{"imports":null}`, `{}`} {
		if err := (implementation{}).SetViewImportMap(refused); err == nil || err.Error() != "the view import map is not a JSON object of string imports" {
			t.Errorf("SetViewImportMap(%s) = %v, want the refusal of its form", refused, err)
		}
	}
}
