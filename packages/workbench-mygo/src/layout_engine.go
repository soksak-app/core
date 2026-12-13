package workbench

import (
	"context"
	"encoding/json"
	"fmt"

	"github.com/tetratelabs/wazero"
	"github.com/tetratelabs/wazero/api"
)

// The layout engine of spec surfaces in mygo (docs/spec/spec-layout.md, F2183): the one crate packages/layout built for wasm32, run by
// wazero (pure Go, no cgo), through the plain ABI that the page calls the same way (packages/workbench/layout-engine.js): alloc the
// input, solve, read the packed place and length of the answer, free both.

// LayoutEngine runs the module of the layout engine.
type LayoutEngine struct {
	runtime wazero.Runtime
	module  api.Module
	alloc   api.Function
	solve   api.Function
	free    api.Function
	kinds   api.Function
}

// LayoutAnswer is the answer of one solve: the rect of each node by its id and the width of each leaf whose height at that width the
// engine asks for, or the refusal of the input.
type LayoutAnswer struct {
	Rects map[string]LayoutEngineRect `json:"rects"`
	Ask   map[string]float32          `json:"ask"`
	Error string                      `json:"error"`
}

// LayoutEngineRect is the rect of a node relative to the seat, in the f32 numbers of the engine; Content is the content height of a
// holder of scroll y.
type LayoutEngineRect struct {
	X       float32 `json:"x"`
	Y       float32 `json:"y"`
	W       float32 `json:"w"`
	H       float32 `json:"h"`
	Content float32 `json:"content"`
	// Inset is the border width on the left and the top side of the node, inside which the boxes of its children are placed.
	Inset [2]float32 `json:"inset,omitzero"`
}

// NewLayoutEngine instantiates the module wasm of the layout engine.
func NewLayoutEngine(ctx context.Context, wasm []byte) (*LayoutEngine, error) {
	runtime := wazero.NewRuntime(ctx)
	module, err := runtime.Instantiate(ctx, wasm)
	if err != nil {
		runtime.Close(ctx)
		return nil, fmt.Errorf("the layout engine module: %w", err)
	}
	engine := &LayoutEngine{runtime: runtime, module: module,
		alloc: module.ExportedFunction("soksak_layout_alloc"), solve: module.ExportedFunction("soksak_layout_solve"), free: module.ExportedFunction("soksak_layout_free"),
		kinds: module.ExportedFunction("soksak_layout_kinds")}
	if engine.alloc == nil || engine.solve == nil || engine.free == nil || engine.kinds == nil {
		runtime.Close(ctx)
		return nil, fmt.Errorf("the layout engine module exports no soksak_layout_alloc, soksak_layout_solve, soksak_layout_free or soksak_layout_kinds")
	}
	return engine, nil
}

// Close ends the runtime of the engine.
func (e *LayoutEngine) Close(ctx context.Context) error { return e.runtime.Close(ctx) }

// Solve gives the answer of the engine for input, a value of the JSON form {tree, seat, measure} of docs/spec/spec-layout.md.
func (e *LayoutEngine) Solve(ctx context.Context, input any) (LayoutAnswer, error) {
	var answer LayoutAnswer
	bytes, err := json.Marshal(input)
	if err != nil {
		return answer, fmt.Errorf("the layout input: %w", err)
	}
	placed, err := e.alloc.Call(ctx, uint64(len(bytes)))
	if err != nil {
		return answer, fmt.Errorf("soksak_layout_alloc: %w", err)
	}
	place := uint32(placed[0])
	if !e.module.Memory().Write(place, bytes) {
		return answer, fmt.Errorf("the layout input of %d bytes does not fit the memory of the module at %d", len(bytes), place)
	}
	// The answer is packed as (place << 32) | length.
	packed, err := e.solve.Call(ctx, uint64(place), uint64(len(bytes)))
	if err != nil {
		return answer, fmt.Errorf("soksak_layout_solve: %w", err)
	}
	at, length := uint32(packed[0]>>32), uint32(packed[0])
	out, ok := e.module.Memory().Read(at, length)
	if !ok {
		return answer, fmt.Errorf("the layout answer of %d bytes at %d is outside the memory of the module", length, at)
	}
	err = json.Unmarshal(out, &answer)
	if _, freeErr := e.free.Call(ctx, uint64(at), uint64(length)); freeErr != nil && err == nil {
		err = fmt.Errorf("soksak_layout_free: %w", freeErr)
	}
	return answer, err
}

// Kinds returns the kinds table that the engine embeds (packages/layout/kinds.json), the JSON text {generated, kinds}.
func (e *LayoutEngine) Kinds(ctx context.Context) ([]byte, error) {
	packed, err := e.kinds.Call(ctx)
	if err != nil {
		return nil, fmt.Errorf("soksak_layout_kinds: %w", err)
	}
	at, length := uint32(packed[0]>>32), uint32(packed[0])
	out, ok := e.module.Memory().Read(at, length)
	if !ok {
		return nil, fmt.Errorf("the kinds table of %d bytes at %d is outside the memory of the module", length, at)
	}
	table := append([]byte(nil), out...)
	if _, err := e.free.Call(ctx, uint64(at), uint64(length)); err != nil {
		return nil, fmt.Errorf("soksak_layout_free: %w", err)
	}
	return table, nil
}
