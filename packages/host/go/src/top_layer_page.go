// The layer document of the top layer of a page host (docs/spec/native-surfaces.md#top-layer).

package host

import "encoding/json"

// TopLayerViewport is the size of the main page, which the layer web view takes.
type TopLayerViewport struct {
	W float64 `json:"w"`
	H float64 `json:"h"`
}

// TopLayerDrawRequest is the argument of topLayerDraw: the drawings of the parts, the viewport, and the style sheets text when it
// changed.
type TopLayerDrawRequest struct {
	Revision uint64           `json:"revision"`
	CSS      *string          `json:"css,omitempty"`
	Viewport TopLayerViewport `json:"viewport"`
	Parts    json.RawMessage  `json:"parts"`
}

// TopLayerContent is the whole content of the layer document.
type TopLayerContent struct {
	Revision uint64           `json:"revision"`
	CSS      string           `json:"css"`
	Viewport TopLayerViewport `json:"viewport"`
	Parts    json.RawMessage  `json:"parts"`
}

// pageTopLayer is the layer document of a window: its web view once created and its last content.
type pageTopLayer struct {
	view    *nativeWebview
	content TopLayerContent
}

// take is a stub.
func (l *pageTopLayer) take(req TopLayerDrawRequest) TopLayerContent { return TopLayerContent{} }
