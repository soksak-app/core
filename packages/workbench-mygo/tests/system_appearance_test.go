package workbench_test

// The tests run without an application, so the appearance operations of the platform are answered by the light appearance and an
// observer that never reports a change. The mode system then resolves to light.
var (
	systemAppearance = func() (bool, error) { return false, nil }
	systemWatch      = func(func(bool)) error { return nil }
)
