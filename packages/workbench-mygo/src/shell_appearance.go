package workbench

// The application gives each shell the dark flag of the system appearance, which the settings resolve the mode system from
// (docs/spec/settings.md#pages).

// SetSystemAppearance records the dark flag of the system appearance in the settings.
func (s *Shell) SetSystemAppearance(dark bool) {
	s.settings.SetSystemDark(dark)
}
