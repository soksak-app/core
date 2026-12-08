//go:build !windows

package platform

// AgentFixtures is nil: macOS and Linux start the fixture agents, scripts of sh, and register the running sok of an application.
func AgentFixtures() error { return nil }
