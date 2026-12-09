// The layer document of the top layer of a page host (docs/spec/native-surfaces.md#top-layer).

package host

import (
	"encoding/json"
	"fmt"
	"unsafe"
)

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

// pageTopLayer is the layer document of a window: its web view once created, the layer that the platform adopted it as, and its
// last content.
type pageTopLayer struct {
	view    *nativeWebview
	layer   unsafe.Pointer
	content TopLayerContent
}

// take keeps the drawing of req as the content of the document: the style sheets text stays the last one sent when req carries
// none, and the parts are a list.
func (l *pageTopLayer) take(req TopLayerDrawRequest) TopLayerContent {
	if req.CSS != nil {
		l.content.CSS = *req.CSS
	}
	l.content.Revision = req.Revision
	l.content.Viewport = req.Viewport
	l.content.Parts = req.Parts
	if len(l.content.Parts) == 0 || string(l.content.Parts) == "null" {
		l.content.Parts = json.RawMessage("[]")
	}
	return l.content
}

// TopLayerDraw gives the layer document the drawing of the page. The first drawing of the window creates the layer web view, a
// transparent native web view that the platform adopts as the top layer at once, so it takes no point before its items come; the
// document asks for the content when it loads. Later drawings reach the document as the event top-layer-content.
func (s *Surfaces) TopLayerDraw(req TopLayerDrawRequest) error {
	if s.window == nil {
		return errNoWindow
	}
	if !system.DrawsPageTopLayer() {
		return fmt.Errorf("the platform draws no top layer of a page")
	}
	s.mu.Lock()
	previous := s.pageLayer.content.Viewport
	content := s.pageLayer.take(req)
	view := s.pageLayer.view
	s.mu.Unlock()
	if view == nil {
		return s.createPageLayer(content.Viewport)
	}
	if content.Viewport != previous {
		view.SetBounds(0, 0, content.Viewport.W, content.Viewport.H)
	}
	event := map[string]any{"revision": content.Revision, "viewport": content.Viewport, "parts": content.Parts}
	if req.CSS != nil {
		event["css"] = content.CSS
	}
	return emitModalEvent(view, "top-layer-content", event)
}

// createPageLayer creates the layer web view of the window and adopts it as the top layer.
func (s *Surfaces) createPageLayer(viewport TopLayerViewport) error {
	view, err := newNativeWebview(s, nativeWebviewOptions{
		URL: "/top-layer.html", Width: viewport.W, Height: viewport.H,
		Hidden: true, Transparent: true, Name: "top-layer",
	})
	if err != nil {
		return fmt.Errorf("create top layer webview: %w", err)
	}
	var layer unsafe.Pointer
	var adoptErr error
	mainThreadStep(func() {
		layer, adoptErr = system.AdoptTopLayer(s.window.NativeWindow(), view.handle)
		if adoptErr == nil {
			system.SetWebviewHidden(view.handle, false)
		}
	})
	if adoptErr != nil {
		view.Close()
		return fmt.Errorf("top layer: %w", adoptErr)
	}
	s.mu.Lock()
	s.pageLayer.view = view
	s.pageLayer.layer = layer
	s.mu.Unlock()
	return nil
}

// pageLayerView answers the layer web view when viewID names it, else the refusal of a call of another document.
func (s *Surfaces) pageLayerView(viewID uint64, call string) error {
	s.mu.Lock()
	view := s.pageLayer.view
	s.mu.Unlock()
	if view == nil || view.id != viewID {
		return fmt.Errorf("%s: the calling document is not the layer document of the window", call)
	}
	return nil
}

// topLayerContent answers the layer document its whole content when it loads.
func (s *Surfaces) topLayerContent(viewID uint64) (TopLayerContent, error) {
	if err := s.pageLayerView(viewID, "topLayerContent"); err != nil {
		return TopLayerContent{}, err
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.pageLayer.content, nil
}

// topLayerDrawn relays to the main page that the layer document drew revision.
func (s *Surfaces) topLayerDrawn(viewID uint64, revision uint64) error {
	if err := s.pageLayerView(viewID, "topLayerDrawn"); err != nil {
		return err
	}
	s.Emit("top-layer-drawn", map[string]any{"revision": revision})
	return nil
}

// topLayerPick relays a click in a copy to the main page, which clicks the same element of the real part.
func (s *Surfaces) topLayerPick(viewID uint64, revision uint64, part string, path []int) error {
	if err := s.pageLayerView(viewID, "topLayerPick"); err != nil {
		return err
	}
	if path == nil {
		path = []int{}
	}
	s.Emit("top-layer-pick", map[string]any{"revision": revision, "part": part, "path": path})
	return nil
}

// closePageLayer closes the layer web view of a closed window. Call it on the UI thread after closeTopLayer, which took the hit
// rule away from a layer that held items; a view that never held items closes with its adoption.
func (s *Surfaces) closePageLayer() {
	s.mu.Lock()
	view := s.pageLayer.view
	s.pageLayer = pageTopLayer{}
	s.mu.Unlock()
	if view != nil {
		view.Close()
	}
}

// clearPageLayer empties the layer document when the page of the window ends: a new page draws its own layer from revision 1.
func (s *Surfaces) clearPageLayer() {
	s.mu.Lock()
	view := s.pageLayer.view
	s.pageLayer.content = TopLayerContent{Parts: json.RawMessage("[]")}
	s.mu.Unlock()
	if view == nil {
		return
	}
	if err := emitModalEvent(view, "top-layer-content", map[string]any{"revision": 0, "css": "", "parts": []any{}}); err != nil {
		LogError("top layer", err)
	}
}
