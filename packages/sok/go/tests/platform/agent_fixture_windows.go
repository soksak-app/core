package platform

import "errors"

// AgentFixtures is the reason that the checks of the agent setup do not run on Windows: the fixture agents of
// docs/spec/cases/setup/fixture.sh are scripts of sh, which Windows does not start, and the registration of the running sok of an
// application is not implemented on Windows (docs/spec/cli.md#mcp-registration).
func AgentFixtures() error {
	return errors.New("the fixture agents are scripts of sh and the registration of the running sok is not implemented on windows")
}
