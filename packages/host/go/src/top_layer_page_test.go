package host

// The layer document of the top layer of a page host (docs/spec/native-surfaces.md#top-layer).

import (
	"encoding/json"
	"testing"
)

// A drawing that carries no style sheets text keeps the last one, so a layer document that loads later receives the whole content.
// contract: top-layer.page.content-keeps-the-style-sheets
func TestTopLayerPageKeepsTheStyleSheets(t *testing.T) {
	var layer pageTopLayer
	css := "a{}"
	layer.take(TopLayerDrawRequest{Revision: 1, CSS: &css, Viewport: TopLayerViewport{W: 800, H: 600}, Parts: json.RawMessage(`[{"id":"toast 0"}]`)})
	got := layer.take(TopLayerDrawRequest{Revision: 2, Viewport: TopLayerViewport{W: 800, H: 600}, Parts: json.RawMessage(`[]`)})
	if got.Revision != 2 || got.CSS != "a{}" || string(got.Parts) != "[]" || got.Viewport.W != 800 {
		t.Fatalf("content = %+v", got)
	}
}

// A drawing without parts is the empty list, never null, which the layer document refuses.
// contract: top-layer.page.content-keeps-the-style-sheets
func TestTopLayerPagePartsAreAList(t *testing.T) {
	var layer pageTopLayer
	if got := layer.take(TopLayerDrawRequest{Revision: 1}); string(got.Parts) != "[]" {
		t.Fatalf("parts = %s", got.Parts)
	}
}
