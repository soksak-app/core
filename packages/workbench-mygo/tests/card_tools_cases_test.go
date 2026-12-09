// The tool row of a card head and the close button of its tabs over the holds of the card (docs/spec/example-model.md#card-tools). The
// page workbench and the gpuikit workbench run the same cases (docs/spec/cases/card-tools.json), so a case is one statement of the row
// that the three workbenches meet.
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

// contract: card.tools.cases-give-the-tools-and-the-tab-closes
func TestCardToolsCases(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "card-tools.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Description string `json:"description"`
		Rows        []struct {
			Name string `json:"name"`
			workbench.CardToolState
			Returns []workbench.CardToolShown `json:"returns"`
		} `json:"rows"`
		TabCloses []struct {
			Name     string `json:"name"`
			Owned    bool   `json:"owned"`
			Closable bool   `json:"closable"`
			Returns  bool   `json:"returns"`
		} `json:"tabCloses"`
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
	for _, kase := range file.Rows {
		t.Run(kase.Name, func(t *testing.T) {
			got := workbench.CardToolRow(declared.CardTools, kase.CardToolState)
			if !reflect.DeepEqual(got, kase.Returns) {
				t.Fatalf("the row is %+v, want %+v", got, kase.Returns)
			}
		})
	}
	for _, kase := range file.TabCloses {
		t.Run(kase.Name, func(t *testing.T) {
			if got := workbench.TabCloseShown(kase.Owned, kase.Closable); got != kase.Returns {
				t.Fatalf("the close button is shown %v, want %v", got, kase.Returns)
			}
		})
	}
}
