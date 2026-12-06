package workbench_test

import (
	"reflect"
	"testing"
)

// fileCall is one call of the file watches of the host: its name and its argument.
type fileCall struct {
	name     string
	argument map[string]any
}

// A file watch of a view passes to filesWatch with the surface and the view source generation of the call, a watch without recursive
// watches the paths alone, an unwatch passes to filesUnwatch, and the refusal of the host is the error of the call
// (docs/spec/native-surfaces.md#file-watches).
// contract: files.watch.view-call-passes-to-the-host
func TestAFileWatchOfAViewPassesToTheHostWithTheGenerationOfTheCall(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := anySurface(t, stored)
	reply := viewCall(t, f, stored, surface, "runtime.files.watch", map[string]any{"paths": []string{"/notes"}, "recursive": true})
	if reply["error"] != nil || !reflect.DeepEqual(reply["result"], map[string]any{"watch": float64(3)}) {
		t.Fatalf("the reply is %v, want the watch 3", reply)
	}
	reply = viewCall(t, f, stored, surface, "runtime.files.watch", map[string]any{"paths": []string{"/notes/a.md"}})
	if reply["error"] != nil || !reflect.DeepEqual(reply["result"], map[string]any{"watch": float64(3)}) {
		t.Fatalf("the reply is %v, want the watch 3", reply)
	}
	for range 2 {
		if reply := viewCall(t, f, stored, surface, "runtime.files.unwatch", map[string]any{"watch": 3}); reply["error"] != nil || reply["result"] != nil {
			t.Fatalf("the unwatch reply is %v", reply)
		}
	}
	reply = viewCall(t, f, stored, surface, "runtime.files.unwatch", map[string]any{"watch": 3})
	failure, _ := reply["error"].(map[string]any)
	if failure == nil || failure["message"] != "file watch: no watch 3" {
		t.Fatalf("the reply is %v, want the refusal of the host", reply)
	}
	want := []fileCall{
		{"filesWatch", map[string]any{"surface": surface, "generation": float64(1), "paths": []any{"/notes"}, "recursive": true}},
		{"filesWatch", map[string]any{"surface": surface, "generation": float64(1), "paths": []any{"/notes/a.md"}, "recursive": false}},
		{"filesUnwatch", map[string]any{"surface": surface, "generation": float64(1), "watch": float64(3)}},
		{"filesUnwatch", map[string]any{"surface": surface, "generation": float64(1), "watch": float64(3)}},
		{"filesUnwatch", map[string]any{"surface": surface, "generation": float64(1), "watch": float64(3)}},
	}
	if !reflect.DeepEqual(stored.files, want) {
		t.Fatalf("the host received %v, want %v", stored.files, want)
	}
}

// A file watch call of another form is refused with the text of the page and makes no host call.
// contract: files.watch.view-call-refuses-its-form
func TestAFileWatchCallOfAnotherFormRunsNothing(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := anySurface(t, stored)
	for _, item := range []struct {
		command string
		params  any
		want    string
	}{
		{"runtime.files.watch", map[string]any{"paths": []string{}}, "view call runtime.files.watch requires paths as a non-empty array of texts"},
		{"runtime.files.watch", map[string]any{"paths": []any{"/notes", 3}}, "view call runtime.files.watch requires paths as a non-empty array of texts"},
		{"runtime.files.watch", map[string]any{}, "view call runtime.files.watch requires paths as a non-empty array of texts"},
		{"runtime.files.watch", map[string]any{"paths": []string{"/notes"}, "recursive": "yes"}, "view call runtime.files.watch requires recursive as a boolean"},
		{"runtime.files.unwatch", map[string]any{"watch": 0}, "view call runtime.files.unwatch requires watch as a positive integer"},
		{"runtime.files.unwatch", map[string]any{"watch": 1.5}, "view call runtime.files.unwatch requires watch as a positive integer"},
		{"runtime.files.unwatch", map[string]any{}, "view call runtime.files.unwatch requires watch as a positive integer"},
	} {
		reply := viewCall(t, f, stored, surface, item.command, item.params)
		failure, _ := reply["error"].(map[string]any)
		if failure == nil || failure["message"] != item.want {
			t.Fatalf("%s %v: the reply is %v, want the refusal %q", item.command, item.params, reply, item.want)
		}
	}
	if len(stored.files) != 0 {
		t.Fatalf("a refused call reached the host: %v", stored.files)
	}
}
