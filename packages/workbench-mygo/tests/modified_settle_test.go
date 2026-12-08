// The questions about modified surfaces before an operation that ends them (docs/spec/plugins.md#tab-reports). The page workbench and
// the gpuikit workbench run the same cases (docs/spec/cases/modified-settle.json), so a case is one statement of the questions and
// their order that the three workbenches meet.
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

func TestModifiedSettleCases(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "modified-settle.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Description string `json:"description"`
		Cases       []struct {
			Name     string                    `json:"name"`
			Spaces   []workbench.SettleSpace   `json:"spaces"`
			Saves    map[string]string         `json:"saves"`
			Modified []string                  `json:"modified"`
			Kept     *string                   `json:"kept"`
			Returns  workbench.ModifiedSettled `json:"returns"`
		} `json:"cases"`
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatal(err)
	}
	for _, kase := range file.Cases {
		t.Run(kase.Name, func(t *testing.T) {
			kept := ""
			if kase.Kept != nil {
				kept = *kase.Kept
			}
			if got := workbench.ModifiedQuestions(kase.Spaces, kase.Saves, kase.Modified, kept); !reflect.DeepEqual(got, kase.Returns) {
				t.Fatalf("the questions are %+v, want %+v", got, kase.Returns)
			}
		})
	}
}
