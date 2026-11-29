package workbench_test

// The party storage of the spaces that the shell saves (docs/spec/parties.md#storage): a save always writes the member parties of
// each space, [] when the space has no party.

import (
	"encoding/json"
	"testing"
)

// A save writes parties [] for a space that the window does not show and that was read without the member.
func TestASaveWritesAnEmptyPartiesMemberForEverySpace(t *testing.T) {
	project := storedProject(tab("tab-aaaaaa", "notes"))
	other := map[string]any{"xs": []float64{0, 1}, "ys": []float64{0, 1}, "paidBy": map[string]any{}, "cards": []map[string]any{{
		"id": "main", "c0": 0, "c1": 1, "r0": 0, "r1": 1, "data": map[string]any{"tabs": []map[string]any{tab("tab-bbbbbb", "notes")}, "activeId": "tab-bbbbbb"}}}}
	project["spaces"] = append(project["spaces"].([]map[string]any), map[string]any{"id": "spc-bbbbbb", "title": "other", "layout": map[string]any{"state": other}})
	stored := &storedHost{projects: []map[string]any{project}}
	f := newTabShell(t, stored)
	f.open(t)
	encoded, err := json.Marshal(stored.projects[0]["spaces"])
	if err != nil {
		t.Fatal(err)
	}
	var spaces []map[string]json.RawMessage
	if err := json.Unmarshal(encoded, &spaces); err != nil {
		t.Fatal(err)
	}
	for _, space := range spaces {
		if got := string(space["parties"]); got != "[]" {
			t.Fatalf("the saved space %s holds parties %q, want []", space["id"], got)
		}
	}
}
