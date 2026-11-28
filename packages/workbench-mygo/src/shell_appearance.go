package workbench

// The status core.appearance is the appearance of the system, dark or light. The application holds the flag and gives it to each shell
// (docs/spec/exposure.md#workbench-statuses), and the settings resolve the mode system from it (docs/spec/settings.md#pages).

// registerAppearance adds the status core.appearance.
func (s *Shell) registerAppearance() {
	s.registry.Status("core.appearance", func() any { return map[string]string{"mode": s.settings.SystemAppearance()} })
}

// SetSystemAppearance records the dark flag of the system appearance and publishes the status to the watchers of the workbench.
func (s *Shell) SetSystemAppearance(dark bool) {
	s.settings.SetSystemDark(dark)
	if err := s.registry.Changed(); err != nil {
		s.fail(err)
	}
}
