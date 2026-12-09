package workbench_test

import (
	"encoding/json"
	"os"
	"strings"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// core.url.open opens a web address in a web plugin of the window of its caller (docs/spec/cli.md#opening-an-address).

// urlCases are the shared cases of docs/spec/cases/url-open.json.
type urlCases struct {
	Targets []struct {
		Target  string          `json:"target"`
		Parsed  json.RawMessage `json:"parsed"`
		Refused string          `json:"refused"`
	} `json:"targets"`
	Addresses []struct {
		URL      string `json:"url"`
		Accepted bool   `json:"accepted"`
	} `json:"addresses"`
}

// contract: url-open.every-case
func TestEveryTargetAndAddressOfTheSharedCasesReadsAsTheSpecificationStates(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/url-open.json")
	if err != nil {
		t.Fatal(err)
	}
	var cases urlCases
	if err := json.Unmarshal(text, &cases); err != nil {
		t.Fatal(err)
	}
	if len(cases.Targets) == 0 || len(cases.Addresses) == 0 {
		t.Fatal("the case file holds no target or no address")
	}
	for _, c := range cases.Targets {
		parsed, err := workbench.ParseURLTarget(c.Target)
		if c.Refused != "" {
			if want := "target " + c.Target + ": " + c.Refused; err == nil || err.Error() != want {
				t.Errorf("target %q: refused with %v, want %q", c.Target, err, want)
			}
			continue
		}
		if err != nil {
			t.Errorf("target %q: refused with %v", c.Target, err)
			continue
		}
		got, _ := json.Marshal(parsed)
		if !sameJSON(t, string(got), string(c.Parsed)) {
			t.Errorf("target %q: parsed %s, want %s", c.Target, got, c.Parsed)
		}
	}
	for _, c := range cases.Addresses {
		err := workbench.CheckURL(c.URL)
		if c.Accepted && err != nil {
			t.Errorf("address %q: refused with %v", c.URL, err)
		}
		if !c.Accepted && (err == nil || err.Error() != c.URL+" is not an http or https address") {
			t.Errorf("address %q: answered %v", c.URL, err)
		}
	}
	if err := workbench.CheckURL("https://a.test/" + strings.Repeat("a", 8192)); err == nil {
		t.Error("an address longer than 8192 characters is accepted")
	}
}

// webDocument is modalDocument with notes in the category web, and twoWebDocument has plain in it too.
var (
	webDocument    = strings.Replace(modalDocument, `"id": "notes", "name": "노트", "description": "notes",`, `"id": "notes", "name": "노트", "description": "notes", "categories": ["web"],`, 1)
	twoWebDocument = strings.Replace(webDocument, `"id": "plain", "name": "plain", "description": "plain",`, `"id": "plain", "name": "plain", "description": "plain", "categories": ["web"],`, 1)
)

// urlApp is modalApp with the plugins of document.
func urlApp(t *testing.T, document string) *tabApp {
	t.Helper()
	stored := &surfaceHost{}
	stored.installed = document
	stored.projects = []map[string]any{storedProject(map[string]any{"id": "tab-aaaaaa", "plugin": "notes", "title": "a", "role": nil, "params": map[string]any{"url": "https://a.test/"}})}
	f := newTabApp(t, stored, document)
	f.command("core.project.activate", map[string]string{"id": "prj-a"})
	return f
}

// fromTab is the caller of the surface of the tab tab-aaaaaa.
var fromTab = map[string]string{"kind": "surface", "surface": "tab-aaaaaa"}

// openURL runs core.url.open for the caller and returns its result and the message of its error.
func (f *tabApp) openURL(caller any, url, target string) (map[string]any, string) {
	f.t.Helper()
	params := map[string]any{"url": url}
	if target != "" {
		params["target"] = target
	}
	result, failure := f.run(caller, "core.url.open", params)
	answer, _ := result.(map[string]any)
	return answer, failure
}

func TestAnAddressOpensAsAModalWhosePlaceIsRightOfTheCardOfItsCaller(t *testing.T) {
	f := urlApp(t, webDocument)
	result, failure := f.openURL(fromTab, "https://sign.test/a", "")
	if failure != "" || result["target"] != "modal" || result["plugin"] != "notes" || result["card"] != nil || !strings.HasSuffix(result["tab"].(string), "/notes/@modal-1") {
		t.Fatalf("core.url.open answered %v %s", result, failure)
	}
	modals := f.modals()
	place, _ := json.Marshal(modals[0]["place"])
	params, _ := json.Marshal(modals[0]["params"])
	if len(modals) != 1 || modals[0]["opener"] != "tab-aaaaaa" || !sameJSON(t, string(place), `{"card":"main","side":"right","neighbour":true}`) || string(params) != `{"url":"https://sign.test/a"}` {
		t.Fatalf("core.modals is %v", modals)
	}
	// tab= names another place of the modal.
	if _, failure := f.openURL(fromTab, "https://sign.test/b", "modal,tab=split:bottom"); failure != "" {
		t.Fatal(failure)
	}
	if place, _ := json.Marshal(f.modals()[1]["place"]); !sameJSON(t, string(place), `{"card":"main","side":"bottom","neighbour":true}`) {
		t.Fatalf("the second modal has the place %s", place)
	}
}

func TestAnAddressOpensAsATabInTheCardOfItsCallerInANamedCardOrInTheNeighbour(t *testing.T) {
	f := urlApp(t, webDocument)
	result, failure := f.openURL(fromTab, "https://a.test/tab", "tab")
	if failure != "" || result["target"] != "tab" || result["card"] != "main" || !strings.HasPrefix(result["tab"].(string), "tab-") {
		t.Fatalf("the tab target answered %v %s", result, failure)
	}
	first, failure := f.openURL(fromTab, "https://a.test/below-1", "split:bottom")
	if failure != "" || first["card"] == "main" {
		t.Fatalf("the first split answered %v %s", first, failure)
	}
	second, failure := f.openURL(fromTab, "https://a.test/below-2", "split:bottom")
	if failure != "" || second["card"] != first["card"] || second["tab"] == first["tab"] {
		t.Fatalf("the second split answered %v %s, want a new tab in %v", second, failure, first["card"])
	}
	named, failure := f.openURL(map[string]string{"kind": "core"}, "https://a.test/named", "card:"+first["card"].(string))
	if failure != "" || named["card"] != first["card"] {
		t.Fatalf("the named card answered %v %s", named, failure)
	}
	if _, failure := f.openURL(fromTab, "https://a.test/none", "card:card-none"); !strings.Contains(failure, "card card-none is not in the layout of window") {
		t.Fatalf("an unknown card failed with %q", failure)
	}
}

func TestCoreURLOpenRefusesWhatItCannotOpen(t *testing.T) {
	f := urlApp(t, webDocument)
	cases := []struct {
		caller      any
		url, target string
		want        string
	}{
		{outside, "https://a.test/", "", "core.url.open opens an address for a surface or for core; the caller is outside every surface"},
		{fromTab, "file:///etc/passwd", "", "file:///etc/passwd is not an http or https address"},
		{fromTab, "https://a.test/", "window", "target window: window is not modal, tab, card:<id> or split:<side>"},
		{fromTab, "https://a.test/", "modal,plugin=other", "plugin other is not a web plugin of the window"},
	}
	for _, c := range cases {
		if _, failure := f.openURL(c.caller, c.url, c.target); failure != c.want {
			t.Errorf("core.url.open %s %q failed with %q, want %q", c.url, c.target, failure, c.want)
		}
	}
	if none := urlApp(t, modalDocument); true {
		if _, failure := none.openURL(fromTab, "https://a.test/", ""); failure != "the window has no web plugin" {
			t.Errorf("a window without a web plugin failed with %q", failure)
		}
	}
	two := urlApp(t, twoWebDocument)
	if _, failure := two.openURL(fromTab, "https://a.test/", ""); failure != "the window has the web plugins notes, plain; name one with plugin=<id>" {
		t.Errorf("a window with two web plugins failed with %q", failure)
	}
	if _, failure := two.openURL(fromTab, "https://a.test/", "modal,plugin=plain"); failure != "plugin plain does not declare the presentation modal" {
		t.Errorf("a web plugin without the modal failed with %q", failure)
	}
	if result, failure := two.openURL(fromTab, "https://a.test/", "tab,plugin=plain"); failure != "" || result["plugin"] != "plain" {
		t.Errorf("plugin=plain answered %v %q", result, failure)
	}
	if len(f.modals()) != 0 {
		t.Fatalf("a refused open added a modal: %v", f.modals())
	}
}
