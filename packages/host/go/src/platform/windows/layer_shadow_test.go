package windows

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"
)

// The alpha of each pixel of each case of docs/spec/cases/layer-shadow.json is the alpha that the shadow host draws, as the Rust host
// draws it.
// contract: surface-host.a-layer-host-has-rounded-corners-and-a-shadow-host
func TestTheShadowOfALayerHostHasTheAlphaOfEachCase(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "..", "..", "..", "docs", "spec", "cases", "layer-shadow.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []struct {
			Name   string  `json:"name"`
			Width  int32   `json:"width"`
			Height int32   `json:"height"`
			Scale  float64 `json:"scale"`
			Pixels []struct {
				X     int32  `json:"x"`
				Y     int32  `json:"y"`
				Alpha uint32 `json:"alpha"`
			} `json:"pixels"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatal(err)
	}
	if len(file.Cases) == 0 {
		t.Fatal("layer-shadow.json has no case")
	}
	for _, c := range file.Cases {
		pixels := shadowPixels(c.Width, c.Height, c.Scale)
		for _, want := range c.Pixels {
			if got := pixels[int(want.Y)*int(c.Width)+int(want.X)] >> 24; got != want.Alpha {
				t.Errorf("%s: the alpha at %d, %d is %d, want %d", c.Name, want.X, want.Y, got, want.Alpha)
			}
		}
	}
}
