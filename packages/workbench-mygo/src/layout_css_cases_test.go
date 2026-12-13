package workbench

import (
	"context"
	"encoding/json"
	"fmt"
	"math"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

// The layout engine built for wasm32, run by wazero in mygo, against the cases that Chrome measured and the inputs that the engine
// refuses (packages/layout/css/README.md, F2183), and against the native crate on random trees.

const layoutCSS = "../../layout/css"

// solveText gives the text of the answer of the module for the text of an input, as the module writes it.
func solveText(t *testing.T, engine *LayoutEngine, input string) string {
	t.Helper()
	ctx := context.Background()
	placed, err := engine.alloc.Call(ctx, uint64(len(input)))
	if err != nil {
		t.Fatal(err)
	}
	if !engine.module.Memory().Write(uint32(placed[0]), []byte(input)) {
		t.Fatalf("the input of %d bytes does not fit the memory of the module", len(input))
	}
	packed, err := engine.solve.Call(ctx, placed[0], uint64(len(input)))
	if err != nil {
		t.Fatal(err)
	}
	at, length := uint32(packed[0]>>32), uint32(packed[0])
	out, ok := engine.module.Memory().Read(at, length)
	if !ok {
		t.Fatalf("the answer of %d bytes at %d is outside the memory of the module", length, at)
	}
	answer := string(out)
	if _, err := engine.free.Call(ctx, uint64(at), uint64(length)); err != nil {
		t.Fatal(err)
	}
	return answer
}

func cssEngine(t *testing.T) *LayoutEngine {
	t.Helper()
	ctx := context.Background()
	engine, err := NewLayoutEngine(ctx, layoutWasm(t))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { engine.Close(ctx) })
	return engine
}

func readLayoutCSS(t *testing.T, path string, value any) {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal(data, value); err != nil {
		t.Fatalf("%s: %v", path, err)
	}
}

type cssAnswer struct {
	Rects map[string]map[string]any `json:"rects"`
	Error *string                   `json:"error"`
}

func TestTheWasmLayoutEngineGivesTheRectsOfChrome(t *testing.T) {
	engine := cssEngine(t)
	files, err := filepath.Glob(layoutCSS + "/cases/*.json")
	if err != nil || len(files) == 0 {
		t.Fatalf("no files of cases: %v", err)
	}
	failed, count := []string{}, 0
	for _, path := range files {
		var file struct {
			Cases []struct {
				Name    string                        `json:"name"`
				Tree    json.RawMessage               `json:"tree"`
				Seat    json.RawMessage               `json:"seat"`
				Measure json.RawMessage               `json:"measure"`
				Rects   map[string]map[string]float64 `json:"rects"`
			} `json:"cases"`
		}
		readLayoutCSS(t, path, &file)
		for _, each := range file.Cases {
			count++
			var answer cssAnswer
			text := solveText(t, engine, fmt.Sprintf(`{"tree":%s,"seat":%s,"measure":%s}`, each.Tree, each.Seat, each.Measure))
			if err := json.Unmarshal([]byte(text), &answer); err != nil {
				t.Fatalf("%s: %v", each.Name, err)
			}
			if answer.Error != nil {
				failed = append(failed, each.Name+": refused: "+*answer.Error)
				continue
			}
			found := []string{}
			for id, want := range each.Rects {
				got, ok := answer.Rects[id]
				if ok != (want != nil) {
					found = append(found, fmt.Sprintf("%s has a rect: %v, in Chrome: %v", id, ok, want != nil))
					continue
				}
				for key, value := range want {
					// A number within a step of the grid of Chrome, 1/64 px.
					if number, ok := got[key].(float64); !ok || !(math.Abs(number-value) <= 1.0/64) {
						found = append(found, fmt.Sprintf("%s %s %v, Chrome %v", id, key, got[key], value))
					}
				}
			}
			if len(found) > 0 {
				failed = append(failed, each.Name+": "+strings.Join(found, "; "))
			}
		}
	}
	if len(failed) > 0 {
		t.Errorf("%d of %d cases fail\n%s", len(failed), count, strings.Join(failed, "\n"))
	}
}

func TestTheWasmLayoutEngineRefusesEachRefusedInput(t *testing.T) {
	engine := cssEngine(t)
	var file struct {
		Refused []struct {
			Name  string   `json:"name"`
			Input string   `json:"input"`
			Says  []string `json:"says"`
		} `json:"refused"`
	}
	readLayoutCSS(t, layoutCSS+"/refused.json", &file)
	for _, each := range file.Refused {
		var answer cssAnswer
		if err := json.Unmarshal([]byte(solveText(t, engine, each.Input)), &answer); err != nil {
			t.Fatalf("%s: %v", each.Name, err)
		}
		if answer.Error == nil {
			t.Errorf("%s: accepted", each.Name)
			continue
		}
		for _, word := range each.Says {
			if !strings.Contains(*answer.Error, word) {
				t.Errorf("%s: %q does not name %s", each.Name, *answer.Error, word)
			}
		}
	}
}

// The random trees of a stored seed give the bytes of the native crate (packages/layout/examples/layout_solve.rs).
func TestTheWasmLayoutEngineGivesTheBytesOfTheNativeCrate(t *testing.T) {
	engine := cssEngine(t)
	inputs, err := exec.Command("node", layoutCSS+"/random.mjs", "2183", "1000").Output()
	if err != nil {
		t.Fatalf("random.mjs: %v", err)
	}
	native := exec.Command("cargo", "run", "--release", "--locked", "-q", "-p", "soksak-layout", "--example", "layout_solve")
	native.Dir = "../../.."
	native.Stdin = strings.NewReader(string(inputs))
	answers, err := native.Output()
	if err != nil {
		t.Fatalf("layout_solve: %v", err)
	}
	given := strings.Split(strings.TrimSuffix(string(inputs), "\n"), "\n")
	wanted := strings.Split(strings.TrimSuffix(string(answers), "\n"), "\n")
	if len(given) != len(wanted) {
		t.Fatalf("%d inputs and %d answers", len(given), len(wanted))
	}
	for index, input := range given {
		if strings.HasPrefix(wanted[index], `{"error"`) {
			t.Errorf("tree %d: refused: %s", index, wanted[index])
		} else if got := solveText(t, engine, input); got != wanted[index] {
			t.Errorf("tree %d: the module gives %s, the native crate %s", index, got, wanted[index])
		}
	}
}
