package workbench

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"testing"

	"github.com/egoist/mygo/ui"
)

// The drawing of the overflow of the layer buttons of the status bar (docs/spec/cases/layer-overflow-drawn.json,
// docs/spec/plugins.md#layers, Status bar overflow drawing): the bar measures each layer button in its forms and the fold button in the
// fonts of mygo, folds them by OverflowLayers for the room of the bar and draws the items of the result, as the page and gpuikit do.

// drawnCaseLayer is a layer of a case of layer-overflow-drawn.json, an entry of core.layers.
type drawnCaseLayer struct {
	Tab      string `json:"tab"`
	Title    string `json:"title"`
	Activity string `json:"activity"`
}

// drawnBar is what the work status bar draws for the layers of a case at a room: the items in their order, the span of the layer, fold
// and activity elements from the left of the first to the right of the last, the room, and the widths of each layer that it measured.
type drawnBar struct {
	items  []map[string]any
	span   float32
	room   float32
	layers []OverflowLayer
	fold   float32
	gap    float32
	labels []string
}

// drawCase draws the work status bar of a shell of the declared palette and scale with layers, at a width whose other items leave room
// for the layer buttons, and reads the items that it draws in their order.
func drawCase(t *testing.T, layers []drawnCaseLayer, room float32) drawnBar {
	t.Helper()
	s := narrowShell(t)
	s.binder = NewBinder(NewRegistry(s.options.Declared), nil)
	s.picker.drawn = map[string]ui.Element{}
	entries := make([]workStatusBarLayersItem, 0, len(layers))
	for _, layer := range layers {
		entries = append(entries, workStatusBarLayersItem{tab: layer.Tab, plugin: "p", title: layer.Title, activity: layer.Activity})
	}
	values := workStatusBarValues{theme: "t", mode: "m"}
	buttons := map[string][3]float32{}
	drawn := drawnBar{room: room, gap: s.metrics.statusbarGap}
	tester := ui.NewTester(func(c *ui.Context) {
		measure := s.statusMeasure(c)
		width := room + 2*s.metrics.statusbarPad
		for _, other := range statusOthers(measure, values) {
			width += other + s.metrics.statusbarGap
		}
		drawn.layers = drawn.layers[:0]
		for _, entry := range entries {
			buttons[entry.tab] = [3]float32{measure.buttonWidth(entry, "title"), measure.buttonWidth(entry, "short"), measure.buttonWidth(entry, "icon")}
			activity := entry.activity
			drawn.layers = append(drawn.layers, OverflowLayer{Tab: entry.tab, Activity: &activity, Title: float64(measure.layerWidth(entry, "title")),
				Short: float64(measure.layerWidth(entry, "short")), Icon: float64(measure.layerWidth(entry, "icon"))})
		}
		drawn.fold = measure.foldWidth(foldLabel(len(entries)))
		values.layers, s.statusFolds = drawnStatus(measure, width, statusOthers(measure, values), entries, nil)
		values.folds = nil
		for _, fold := range s.statusFolds {
			values.folds = append(values.folds, fold.item)
		}
		s.workStatusBar(c, width, s.statusBarHeight(), 0, values)
	}, 8000, 200)
	tester.Frame()
	tester.Frame()
	left, right := float32(-1), float32(0)
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			exposed, _ := node.Key.(Exposed) // silent: an element without this key is no item of the bar.
			counted := true
			switch exposed.Name {
			case "core.statusbar.layer":
				// The form is what the element draws: the width of the button in the title, short or icon form.
				widths := buttons[exposed.Item]
				form := "title"
				switch {
				case near(node.Bounds.W, widths[2]):
					form = "icon"
				case near(node.Bounds.W, widths[1]) && !near(widths[1], widths[0]):
					form = "short"
				case !near(node.Bounds.W, widths[0]):
					t.Errorf("the layer button %s is %v wide, none of its widths %v", exposed.Item, node.Bounds.W, widths)
				}
				drawn.items = append(drawn.items, map[string]any{"name": exposed.Name, "key": exposed.Item, "form": form})
			case "core.statusbar.fold":
				counts := numbersOf(node.Label)
				drawn.labels = append(drawn.labels, node.Label)
				if exposed.Item == "lump" {
					drawn.items = append(drawn.items, map[string]any{"name": "core.statusbar.lump", "key": "lump", "attention": counts[0], "count": counts[0] + counts[1]})
				} else {
					drawn.items = append(drawn.items, map[string]any{"name": exposed.Name, "key": "fold", "count": counts[0]})
				}
			case "core.activity.layer":
			default:
				counted = false
			}
			if counted {
				if left < 0 || node.Bounds.X < left {
					left = node.Bounds.X
				}
				right = max(right, node.Bounds.X+node.Bounds.W)
			}
			walk(node.Children)
		}
	}
	walk(tester.ElementTree())
	drawn.span = right - max(left, 0)
	return drawn
}

// near tells whether two widths are one, within half a point of the layout.
func near(a, b float32) bool { return a-b < 0.5 && b-a < 0.5 }

// numbersOf are the numbers of a label in their order.
func numbersOf(label string) []int {
	var numbers []int
	for _, text := range regexp.MustCompile(`\d+`).FindAllString(label, -1) {
		number, err := strconv.Atoi(text)
		if err != nil {
			panic(err)
		}
		numbers = append(numbers, number)
	}
	return numbers
}

// expectedItems are the items of OverflowLayers for the measured widths, as the drawn items name them.
func expectedItems(drawn drawnBar, room float32) []map[string]any {
	items := []map[string]any{}
	for _, item := range OverflowLayers(drawn.layers, float64(room), float64(drawn.gap), float64(drawn.fold)) {
		switch {
		case item.Lump != nil:
			items = append(items, map[string]any{"name": "core.statusbar.lump", "key": "lump", "attention": item.Attention, "count": len(item.Lump)})
		case item.Fold != nil:
			items = append(items, map[string]any{"name": "core.statusbar.fold", "key": "fold", "count": len(item.Fold)})
		default:
			items = append(items, map[string]any{"name": "core.statusbar.layer", "key": item.Tab, "form": item.Form})
		}
	}
	return items
}

// sameItems tells whether two lists of items are one, as JSON.
func sameItems(t *testing.T, a, b any) bool {
	t.Helper()
	left, err := json.Marshal(a)
	if err != nil {
		t.Fatal(err)
	}
	var normal any
	if err := json.Unmarshal(left, &normal); err != nil {
		t.Fatal(err)
	}
	right, err := json.Marshal(b)
	if err != nil {
		t.Fatal(err)
	}
	var other any
	if err := json.Unmarshal(right, &other); err != nil {
		t.Fatal(err)
	}
	return fmt.Sprint(normal) == fmt.Sprint(other)
}

// contract: layer-overflow-drawn.every-case
func TestLayerOverflowDrawnCases(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "layer-overflow-drawn.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Description string `json:"description"`
		Cases       []struct {
			Name    string           `json:"name"`
			Room    float32          `json:"room"`
			Bands   bool             `json:"bands"`
			Layers  []drawnCaseLayer `json:"layers"`
			Returns []map[string]any `json:"returns"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatal(err)
	}
	for _, kase := range file.Cases {
		t.Run(kase.Name, func(t *testing.T) {
			if !kase.Bands {
				drawn := drawCase(t, kase.Layers, kase.Room)
				if !sameItems(t, drawn.items, kase.Returns) {
					t.Fatalf("the bar draws %v, want %v", drawn.items, kase.Returns)
				}
				return
			}
			// Each band of the steps: from the widest room down, the least room at which the result changes.
			probe := drawCase(t, kase.Layers, 4000)
			forms := map[string]bool{}
			for room := float32(4000); room >= 0; room-- {
				want := expectedItems(probe, room)
				if room > 0 && sameItems(t, want, expectedItems(probe, room-1)) {
					continue
				}
				drawn := drawCase(t, kase.Layers, room)
				if !sameItems(t, drawn.items, want) {
					t.Fatalf("at %v the bar draws %v, want %v", room, drawn.items, want)
				}
				last := want[len(want)-1]["name"]
				if last != "core.statusbar.lump" && drawn.span > room+0.5 {
					t.Errorf("at %v the drawn items span %v, more than the room", room, drawn.span)
				}
				for _, item := range want {
					if form, ok := item["form"].(string); ok {
						forms[form] = true
					} else {
						forms[item["name"].(string)] = true
					}
				}
			}
			got := []string{}
			for form := range forms {
				got = append(got, form)
			}
			slices.Sort(got)
			if want := []string{"core.statusbar.fold", "core.statusbar.lump", "icon", "short", "title"}; !slices.Equal(got, want) {
				t.Fatalf("the bands give %v, want %v", got, want)
			}
		})
	}
}

// The attention and running lump reads the count of the layers of attention and the count of the others (docs/spec/plugins.md#layers).
func TestTheLumpReadsItsCounts(t *testing.T) {
	layers := []drawnCaseLayer{{Tab: "a", Title: "manager-spec-of-the-room", Activity: "attention"}, {Tab: "b", Title: "manager-design-and-review", Activity: "running"},
		{Tab: "c", Title: "manager-develop-and-test", Activity: "running"}}
	drawn := drawCase(t, layers, 10)
	if len(drawn.labels) != 1 || drawn.labels[0] != "확인 1 · 진행 +2" {
		t.Fatalf("the lump reads %q, want 확인 1 · 진행 +2", drawn.labels)
	}
}
