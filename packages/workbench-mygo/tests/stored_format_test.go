package workbench_test

// The older stored formats of the mygo workbench (docs/spec/plugins.md#older-stored-formats): a read that asks for the stored entry answers
// an entry of a lower format as {format, declared, value}, and runtime.data.migrate stores the migrated value only over the entry that
// the plugin read. Each row of docs/spec/cases/stored-format/entries.json runs through the view calls of a window.

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
)

// storedFormatCase is docs/spec/cases/stored-format/entries.json.
type storedFormatCase struct {
	Declared int `json:"declared"`
	Schema   any `json:"schema"`
	Reads    []struct {
		Stored  json.RawMessage `json:"stored"`
		Entry   bool            `json:"entry"`
		Answer  any             `json:"answer"`
		Refused *int            `json:"refused"`
	} `json:"reads"`
	Migrations []struct {
		Standing json.RawMessage `json:"standing"`
		From     any             `json:"from"`
		Base     *any            `json:"base"`
		Value    any             `json:"value"`
		Answer   *bool           `json:"answer"`
		Error    string          `json:"error"`
		Stored   any             `json:"stored"`
	} `json:"migrations"`
}

func readStoredFormatCase(t *testing.T) storedFormatCase {
	t.Helper()
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "stored-format", "entries.json"))
	if err != nil {
		t.Fatal(err)
	}
	var cases storedFormatCase
	if err := json.Unmarshal(text, &cases); err != nil {
		t.Fatal(err)
	}
	return cases
}

// storedFormatWindow is a tab overlay window whose textprobe tab declares surface.unload and the keys note, of a project, and shared, of
// the plugin, all of the declared format of the case; the overlay gui of guiprobe declares the overlay state of format 3.
func storedFormatWindow(t *testing.T, cases storedFormatCase) *tabOverlayWindow {
	t.Helper()
	if cases.Declared != 3 {
		t.Fatalf("the case declares format %d, and the overlay gui of guiprobe declares 3", cases.Declared)
	}
	schema, err := json.Marshal(cases.Schema)
	if err != nil {
		t.Fatal(err)
	}
	document := tabOverlayDocument(t)
	for _, change := range [][2]string{
		{`"point": {"schema": {"type": "object"}, "default": {}}},`,
			fmt.Sprintf(`"point": {"schema": {"type": "object"}, "default": {}}, "note": {"schema": %s, "default": "none", "format": 3}, "shared": {"schema": %s, "default": "none", "format": 3, "scope": "plugin"}},`, schema, schema)},
		{`"surface": {"program": "textprobe.program",`, `"surface": {"unload": {"format": 3, "maxBytes": 4096}, "program": "textprobe.program",`},
	} {
		changed := strings.Replace(document, change[0], change[1], 1)
		if changed == document {
			t.Fatalf("the installed document holds no %s", change[0])
		}
		document = changed
	}
	return newTabOverlayWindowOf(t, document)
}

// placeStored places stored, an entry or null, as the stored entry of the key note or shared, and lets the window read it.
func placeStored(w *tabOverlayWindow, stored *surfaceHost, key string, entry json.RawMessage) {
	w.t.Helper()
	var value any
	if err := json.Unmarshal(entry, &value); err != nil {
		w.t.Fatal(err)
	}
	if key == "shared" {
		if stored.pluginData == nil {
			stored.pluginData = map[string]map[string]any{}
		}
		keys := map[string]any{}
		for name, held := range stored.pluginData["textprobe"] {
			keys[name] = held
		}
		if value == nil {
			delete(keys, key)
		} else {
			keys[key] = value
		}
		stored.pluginData["textprobe"] = keys
	} else {
		plugins, _ := stored.projects[0]["plugins"].(map[string]any) // silent: a project without data holds no keys.
		keys := map[string]any{}
		if held, ok := plugins["textprobe"].(map[string]any); ok {
			for name, entry := range held {
				keys[name] = entry
			}
		}
		if value == nil {
			delete(keys, key)
		} else {
			keys[key] = value
		}
		stored.projects[0]["plugins"] = map[string]any{"textprobe": keys}
	}
	w.f.shell.Event("workspace-changed", nil)
	w.f.settle()
}

// standingStored returns the stored entry of the key note or shared as decoded JSON, or nil.
func standingStored(t *testing.T, stored *surfaceHost, key string) any {
	t.Helper()
	var held any
	if key == "shared" {
		held = stored.pluginData["textprobe"][key]
	} else if plugins, ok := stored.projects[0]["plugins"].(map[string]any); ok {
		if keys, ok := plugins["textprobe"].(map[string]any); ok {
			held = keys[key]
		}
	}
	text, err := json.Marshal(held)
	if err != nil {
		t.Fatal(err)
	}
	var decoded any
	if err := json.Unmarshal(text, &decoded); err != nil {
		t.Fatal(err)
	}
	return decoded
}

// outcome is the answer or the refusal of a reply, so a row fails by its comparison.
func outcome(reply map[string]any) map[string]any {
	if message := replyError(reply); message != "" {
		return map[string]any{"error": message}
	}
	return map[string]any{"answer": reply["result"]}
}

// decoded returns a value of the case as the reply of a view call decodes it.
func decoded(t *testing.T, value any) any {
	t.Helper()
	text, err := json.Marshal(value)
	if err != nil {
		t.Fatal(err)
	}
	var back any
	if err := json.Unmarshal(text, &back); err != nil {
		t.Fatal(err)
	}
	return back
}

// contract: stored-format.passes-lower-entries
func TestAReadWithEntryAnswersTheStoredEntryUpToTheDeclaredFormat(t *testing.T) {
	cases := readStoredFormatCase(t)
	w := storedFormatWindow(t, cases)
	stored := w.stored
	gui := "overlay/" + w.terminal + "/guiprobe.gui"
	if _, err := (&tabShell{shellFixture: w.f}).apply("core.tab.overlay", `{"tab":"`+w.terminal+`","overlay":"guiprobe.gui","shown":true}`); err != nil {
		t.Fatal(err)
	}
	params := func(entry bool, members map[string]any) any {
		if entry {
			members["entry"] = true
		}
		if len(members) == 0 {
			return nil
		}
		return members
	}
	subjects := []struct {
		name    string
		read    func(entry bool, stored json.RawMessage) map[string]any
		refusal func(format int) string
	}{
		{"tab", func(entry bool, entryText json.RawMessage) map[string]any {
			w.f.shell.TabStates().Write(w.terminal, statePlaced(entryText))
			return w.viewCallReply(w.terminal, "textprobe", "tab.state.read", params(entry, map[string]any{}))
		}, func(format int) string { return fmt.Sprintf("tab %s state format %d is not 3", w.terminal, format) }},
		{"overlay", func(entry bool, entryText json.RawMessage) map[string]any {
			w.f.shell.TabStates().Write(gui, statePlaced(entryText))
			return w.viewCallReply(gui, "guiprobe", "overlay.state.read", params(entry, map[string]any{}))
		}, func(format int) string { return fmt.Sprintf("tab overlay %s state format %d is not 3", gui, format) }},
		{"note", func(entry bool, entryText json.RawMessage) map[string]any {
			placeStored(w, stored, "note", entryText)
			return w.viewCallReply(w.terminal, "textprobe", "runtime.data.get", params(entry, map[string]any{"key": "note"}))
		}, func(format int) string {
			return fmt.Sprintf("project %s plugin textprobe data note: stored format %d is not declared format 3", stored.projects[0]["id"], format)
		}},
		{"shared", func(entry bool, entryText json.RawMessage) map[string]any {
			placeStored(w, stored, "shared", entryText)
			return w.viewCallReply(w.terminal, "textprobe", "runtime.data.get", params(entry, map[string]any{"key": "shared"}))
		}, func(format int) string {
			return fmt.Sprintf("plugin textprobe data shared: stored format %d is not declared format 3", format)
		}},
	}
	for _, subject := range subjects {
		for i, row := range cases.Reads {
			want := map[string]any{"answer": decoded(t, row.Answer)}
			if row.Refused != nil {
				want = map[string]any{"error": subject.refusal(*row.Refused)}
			}
			if got := outcome(subject.read(row.Entry, row.Stored)); !reflect.DeepEqual(got, want) {
				t.Errorf("%s row %d: the read answered %v, want %v", subject.name, i, got, want)
			}
		}
	}
}

// statePlaced is the stored state of an entry of the case: the entry itself, or nil for null, which the store reads as no state.
func statePlaced(entry json.RawMessage) json.RawMessage {
	if string(entry) == "null" {
		return nil
	}
	return entry
}

// contract: stored-format.passes-lower-entries
func TestADataMigrationStoresOnlyOverTheEntryThatThePluginRead(t *testing.T) {
	cases := readStoredFormatCase(t)
	w := storedFormatWindow(t, cases)
	stored := w.stored
	for _, key := range []string{"note", "shared"} {
		for i, row := range cases.Migrations {
			placeStored(w, stored, key, row.Standing)
			params := map[string]any{"key": key, "from": row.From, "value": row.Value}
			if row.Base != nil {
				params["base"] = *row.Base
			}
			want := map[string]any{"error": strings.NewReplacer("<plugin>", "textprobe", "<key>", key).Replace(row.Error)}
			if row.Answer != nil {
				want = map[string]any{"answer": *row.Answer}
			}
			if got := outcome(w.viewCallReply(w.terminal, "textprobe", "runtime.data.migrate", params)); !reflect.DeepEqual(got, want) {
				t.Errorf("%s row %d: the migration answered %v, want %v", key, i, got, want)
			}
			if got, want := standingStored(t, stored, key), decoded(t, row.Stored); !reflect.DeepEqual(got, want) {
				t.Errorf("%s row %d: the key holds %v, want %v", key, i, got, want)
			}
		}
	}
}

func TestAReadWithEntryOfTheDataOfADependencyOrNotABooleanIsRefused(t *testing.T) {
	cases := readStoredFormatCase(t)
	w := storedFormatWindow(t, cases)
	if got, want := replyError(w.viewCallReply(w.terminal, "textprobe", "tab.state.read", map[string]any{"entry": "yes"})),
		"view call tab.state.read entry must be a boolean"; got != want {
		t.Errorf("tab.state.read with entry yes answered %q, want %q", got, want)
	}
	if got, want := replyError(w.viewCallReply(w.terminal, "textprobe", "runtime.data.get", map[string]any{"key": "note", "entry": 1})),
		"view call runtime.data.get entry must be a boolean"; got != want {
		t.Errorf("runtime.data.get with entry 1 answered %q, want %q", got, want)
	}
}

// Only the plugin of a key knows its forms, so a read of the stored entry of a dependency is refused before the store is read
// (docs/spec/plugins.md#older-stored-formats).
func TestADependencyReadWithEntryIsRefused(t *testing.T) {
	f, stored := surfaceShellOf(t, dependencyDocument())
	surface := terminalSurface(t, stored)
	storeBoxNote(f, stored, `"from box"`)
	reply := viewCall(t, f, stored, surface, "runtime.data.get", map[string]any{"key": "note", "plugin": "boxprobe", "entry": true})
	if got := failure(t, reply); got != "view call runtime.data.get boxprobe: only boxprobe migrates its data" {
		t.Fatalf("the read of the stored entry of the dependency is refused with %q", got)
	}
}
