package workbench

import (
	"context"
	"encoding/json"
	"os"
	"os/exec"
	"strings"
	"testing"

	"github.com/tetratelabs/wazero"
)

// The placement rules in the one module of the pure engines (packages/engine-wasm, F2190), run by wazero, give the bytes of the native crate
// over the shared cases.
func TestThePlacementRulesOfTheModuleGiveTheBytesOfTheNativeCrate(t *testing.T) {
	ctx := context.Background()
	runtime := wazero.NewRuntime(ctx)
	defer runtime.Close(ctx)
	module, err := runtime.Instantiate(ctx, layoutWasm(t))
	if err != nil {
		t.Fatal(err)
	}
	var requests []string
	for _, name := range []string{"card-grid", "card-grid-chrome"} {
		data, err := os.ReadFile("../../../docs/spec/cases/placement/" + name + ".json")
		if err != nil {
			t.Fatal(err)
		}
		var file struct {
			Cases []struct {
				Input map[string]json.RawMessage `json:"input"`
			} `json:"cases"`
		}
		if err := json.Unmarshal(data, &file); err != nil {
			t.Fatal(err)
		}
		for _, each := range file.Cases {
			each.Input["run"] = json.RawMessage(`"sizes"`)
			request, err := json.Marshal(each.Input)
			if err != nil {
				t.Fatal(err)
			}
			requests = append(requests, string(request))
		}
	}
	native := exec.Command("cargo", "run", "--release", "--locked", "-q", "-p", "soksak-placement", "--example", "placement_answer")
	native.Dir = "../../.."
	native.Stdin = strings.NewReader(strings.Join(requests, "\n") + "\n")
	out, err := native.Output()
	if err != nil {
		t.Fatalf("placement_answer: %v", err)
	}
	wanted := strings.Split(strings.TrimSuffix(string(out), "\n"), "\n")
	if len(requests) == 0 || len(wanted) != len(requests) {
		t.Fatalf("%d requests and %d answers", len(requests), len(wanted))
	}
	for index, request := range requests {
		place, err := module.ExportedFunction("soksak_placement_alloc").Call(ctx, uint64(len(request)))
		if err != nil {
			t.Fatal(err)
		}
		if !module.Memory().Write(uint32(place[0]), []byte(request)) {
			t.Fatalf("request %d does not fit the memory", index)
		}
		packed, err := module.ExportedFunction("soksak_placement_answer").Call(ctx, place[0], uint64(len(request)))
		if err != nil {
			t.Fatal(err)
		}
		at, length := uint32(packed[0]>>32), uint32(packed[0])
		given, ok := module.Memory().Read(at, length)
		if !ok || string(given) != wanted[index] {
			t.Errorf("request %d: the module gives %s, the native crate %s", index, given, wanted[index])
		}
		if _, err := module.ExportedFunction("soksak_placement_free").Call(ctx, uint64(at), uint64(length)); err != nil {
			t.Fatal(err)
		}
	}
}
