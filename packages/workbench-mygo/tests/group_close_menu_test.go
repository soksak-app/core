// The close menu of a group card (docs/spec/groups.md#headers). The page workbench and the gpuikit workbench run the same cases
// (docs/spec/cases/group-close-menu.json), so a case is one statement of the menu that the three workbenches meet.
package workbench_test

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// contract: group.close-menu.cases-give-the-menu
func TestGroupCloseMenuCases(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "group-close-menu.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Description string `json:"description"`
		Cases       []struct {
			Name       string                     `json:"name"`
			Group      string                     `json:"group"`
			Fullscreen *string                    `json:"fullscreen"`
			Owner      *string                    `json:"owner"`
			Returns    workbench.GroupCloseMenuOf `json:"returns"`
		} `json:"cases"`
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatal(err)
	}
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	for _, kase := range file.Cases {
		t.Run(kase.Name, func(t *testing.T) {
			fullscreen := ""
			if kase.Fullscreen != nil {
				fullscreen = *kase.Fullscreen
			}
			// default: a case without owner is a group of the person (docs/spec/groups.md#owned-groups).
			owner := ""
			if kase.Owner != nil {
				owner = *kase.Owner
			}
			if got := workbench.GroupCloseMenu(declared.CardTools, kase.Group, fullscreen, owner); !reflect.DeepEqual(got, kase.Returns) {
				t.Fatalf("the menu is %+v, want %+v", got, kase.Returns)
			}
		})
	}
}
