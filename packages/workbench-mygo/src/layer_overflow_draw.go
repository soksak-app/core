package workbench

import (
	"fmt"
	"slices"
	"strconv"

	"github.com/egoist/mygo/ui"
)

// The drawing of the overflow of the layer buttons of the status bar (docs/spec/plugins.md#layers, Status bar overflow drawing): the bar
// measures each layer button in its forms and the fold button in its fonts, takes the room that its other items leave and draws the items
// of OverflowLayers, as the page and gpuikit do (docs/spec/cases/layer-overflow-drawn.json).

// layerMeasure gives the widths of the items of the status bar as the generated bar lays them out.
type layerMeasure struct {
	// text is the width of a text at the size of the bar in the font family, as the bar lays out a text.
	text func(text, family string) float32
	// step is a step of the scale, metrics the chrome metrics of the bar, and border the width of a border.
	step    func(name string) float32
	metrics *metrics
	border  float32
	// font and mono are the families of the layer label and of the other texts of the bar.
	font, mono string
}

// buttonWidth is the width of the layer button of entry in form: its icon box, and for title and short the gap and the title, cut at
// w-layer-short for short.
func (m layerMeasure) buttonWidth(entry workStatusBarLayersItem, form string) float32 {
	label := entry.title
	if label == "" {
		label = entry.plugin
	}
	width := m.metrics.statusbarText
	if form != "icon" {
		title := m.text(label, m.font)
		if form == "short" {
			title = min(title, m.step("w-layer-short"))
		}
		width += m.step("u-2") + title
	}
	return width
}

// layerWidth is the width that the layer button of entry takes in form: its button, and the icon of its activity before it with the bar
// gap between them while it has an activity.
func (m layerMeasure) layerWidth(entry workStatusBarLayersItem, form string) float32 {
	width := m.buttonWidth(entry, form)
	if entry.activity != "" {
		width += m.metrics.statusbarText*m.metrics.activityIconEm + m.metrics.statusbarGap
	}
	return width
}

// foldWidth is the width of a fold button of label: its text, its padding u-4 and its border at each side.
func (m layerMeasure) foldWidth(label string) float32 {
	return m.text(label, m.mono) + 2*m.step("u-4") + 2*m.border
}

// foldLabel is the label of the running fold of count buttons.
func foldLabel(count int) string { return "진행 +" + strconv.Itoa(count) }

// lumpLabel is the label of the attention and running lump of count buttons, attention of them of attention.
func lumpLabel(attention, count int) string {
	return fmt.Sprintf("확인 %d · 진행 +%d", attention, count-attention)
}

// drawnFold is a fold button that the bar draws and the tabs that it folds, in the order of the steps.
type drawnFold struct {
	item workStatusBarFoldsItem
	tabs []string
}

// drawnStatus returns the layer buttons that the bar draws in their order and form, and its fold buttons, for the room of the bar, from
// layers, the layers that keep a button of their own in the order of core.layers. The room is the width of the bar less its padding, its
// other items and the bar gap beside each of them; rooms are the waiting buttons, which stand after the layer buttons.
func drawnStatus(m layerMeasure, width float32, others []float32, layers []workStatusBarLayersItem, rooms []workStatusBarRoomsItem) ([]workStatusBarLayersItem, []drawnFold) {
	if len(layers) == 0 {
		return layers, nil
	}
	room := width - 2*m.metrics.statusbarPad
	items := append(slices.Clone(others), make([]float32, 0, len(rooms))...)
	for _, each := range rooms {
		items = append(items, m.text("대기 "+strconv.Itoa(each.count), m.mono))
	}
	// Each other item takes its width and the gap after it; the layer buttons take the gap after the last of them.
	for _, item := range items {
		room -= item + m.metrics.statusbarGap
	}
	overflow := make([]OverflowLayer, 0, len(layers))
	for _, entry := range layers {
		var activity *string
		if entry.activity != "" {
			activity = &entry.activity
		}
		overflow = append(overflow, OverflowLayer{Tab: entry.tab, Activity: activity, Title: float64(m.layerWidth(entry, "title")),
			Short: float64(m.layerWidth(entry, "short")), Icon: float64(m.layerWidth(entry, "icon"))})
	}
	byTab := map[string]workStatusBarLayersItem{}
	for _, entry := range layers {
		byTab[entry.tab] = entry
	}
	drawn := []workStatusBarLayersItem{}
	folds := []drawnFold{}
	for _, item := range OverflowLayers(overflow, float64(room), float64(m.metrics.statusbarGap), float64(m.foldWidth(foldLabel(len(layers))))) {
		switch {
		case item.Lump != nil:
			folds = append(folds, drawnFold{item: workStatusBarFoldsItem{kind: "lump", label: lumpLabel(item.Attention, len(item.Lump)), attention: true}, tabs: item.Lump})
		case item.Fold != nil:
			folds = append(folds, drawnFold{item: workStatusBarFoldsItem{kind: "fold", label: foldLabel(len(item.Fold))}, tabs: item.Fold})
		default:
			entry := byTab[item.Tab]
			entry.form = item.Form
			drawn = append(drawn, entry)
		}
	}
	return drawn, folds
}

// statusMeasure is the measure of the status bar in the fonts of the window.
func (s *Shell) statusMeasure(c *ui.Context) layerMeasure {
	size := s.metrics.statusbarText
	return layerMeasure{
		// A text element lays out at the width of its line.
		text: func(text, family string) float32 { return textWidth(c, text, size, family) },
		step: s.step, metrics: &s.metrics, border: s.palette.BorderWidth,
		font: s.fontToken("font"), mono: s.options.Declared.ChromeValue("ui-mono-font"),
	}
}

// foldParam is the parameter of core.layers.folded: the kind of the fold button, fold for the running fold and lump for the attention
// and running lump.
type foldParam struct {
	Kind string `json:"kind"`
}

// foldAnchor is the anchor key of the fold button of kind, which the status bar records as it draws it.
func foldAnchor(kind string) string { return "core.statusbar.fold/" + kind }

// openFoldedLayers serves core.layers.folded: it opens under the fold button of kind the menu of the layers that it folds, in the order of
// the steps, and closes it when it is open there; a pick shows a hidden layer and hides a shown one. A kind that the bar does not draw is
// refused.
func (s *Shell) openFoldedLayers(value foldParam) error {
	index := slices.IndexFunc(s.statusFolds, func(fold drawnFold) bool { return fold.item.kind == value.Kind })
	anchor := foldAnchor(value.Kind)
	if _, drawn := s.picker.drawn[anchor]; index < 0 || !drawn {
		return fmt.Errorf("the status bar draws no %s button of window %s", value.Kind, s.options.Name)
	}
	if s.toggled(anchor) {
		return nil
	}
	fold := s.statusFolds[index]
	entries := s.layersStatus().([]layerStatusEntry)
	items := make([]pickerItem, 0, len(fold.tabs))
	for _, tab := range fold.tabs {
		at := slices.IndexFunc(entries, func(entry layerStatusEntry) bool { return entry.Tab == tab })
		if at < 0 {
			continue
		}
		entry := entries[at]
		// Each item is the layer, named by its title or else its plugin, with the icon of its plugin, as the layer button draws it.
		item := pickerItem{Key: tab, Name: entry.Plugin, Expose: "core.statusbar.fold-item"}
		if entry.Title != nil {
			item.Name = *entry.Title
		}
		if plugin := s.loadedPlugin(entry.Plugin); plugin != nil {
			item.Icon = plugin.Icon
		}
		items = append(items, item)
	}
	layer, err := s.openPicker(fold.item.label, items, func(tab string) error {
		at := slices.IndexFunc(entries, func(entry layerStatusEntry) bool { return entry.Tab == tab })
		_, err := s.showLayer(tabParam{Tab: tab}, at < 0 || !entries[at].Shown)
		return err
	})
	if err != nil {
		return err
	}
	layer.anchor, layer.start = anchor, true
	return nil
}
