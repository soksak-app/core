package workbench

import "github.com/egoist/mygo/ui"

// drawRenameInput draws the text field of a tab being renamed: the name in its size, the focus border and the selection colour of the
// rename (docs/spec/groups.md#headers), which Escape cancels.
func (s *Shell) drawRenameInput(c *ui.Context, value *string, width, size float32) ui.Element {
	m := s.metrics
	field := s.binder.Bound(ui.TextInputBase(c, value), "core.rename.input").Label(*value).AutoFocus().Shrink(0).Width(width).Height(s.frameLength(m.barTabRootH)).PaddingX(s.frameLength(m.barTabRootPad)).
		Border(s.palette.BorderWidth, s.palette.Focus).Radius(s.radiusSmall()).Background(s.palette.Bg).TextColor(s.palette.Fg).
		FontSize(size).LineHeight(m.lineHeight).
		// The selection is the focus color mixed into bg (docs/spec/groups.md#headers).
		SelectionColor(mixed(s.palette.Focus, s.palette.Bg, m.renameSelectionMix)).
		HandleInput(func(event ui.InputEvent) bool {
			if event.Kind != ui.InputKeyDown || event.Key != ui.KeyEscape {
				return false
			}
			s.binder.run("core.rename.cancel", nil)
			return true
		})
	return field
}
