// Command fixture is the native fixture program of the external commands that the setup operations of sok run
// (docs/spec/cli.md#mcp-registration), the program form of fixture.sh beside it for every system.
//
// A test builds this program and copies or links it into a folder of PATH under the name of the command, `claude`, `codex` or
// `sudo`, with the program extension of the system. Each run appends one line, the command name and its arguments separated by
// spaces, to the file that SETUP_FIXTURE_LOG names.
//
// As `claude` it holds the user scope registration of the configuration file `$CLAUDE_CONFIG_DIR/.claude.json`, or
// `<home>/.claude.json` when CLAUDE_CONFIG_DIR is not set or empty, where <home> is HOME, on Windows USERPROFILE:
//
//	claude mcp add --scope user <name> -- <command> <argument>   writes {"mcpServers": {<name>: {"type": "stdio",
//	                                                              "command": <command>, "args": [<argument>], "env": {}}}}
//	claude mcp remove --scope user <name>                         writes {"mcpServers": {}}
//
// The file holds only that member afterwards. Declared fault points:
//
//	SETUP_FIXTURE_FAIL=add|remove   that subcommand writes nothing, writes two lines to standard error and exits with 7
//	SETUP_FIXTURE_SKIP_WRITE=1      add exits with 0 and writes nothing
//
// As `codex` it holds the registration of the server soksak in $CODEX_HOME/fixture-mcp.json, or <home>/.codex/fixture-mcp.json
// when CODEX_HOME is not set or empty, in the form that `codex mcp get --json` prints:
//
//	codex mcp add soksak -- <command> <argument>   writes the stdio transport of <command> with <argument>, enabled
//	codex mcp remove soksak                         removes the file and prints "Removed global MCP server 'soksak'."
//	codex mcp get soksak --json                     prints the file, or exits with status 1 and "No MCP server named
//	                                                'soksak' found." on standard error when the file does not exist
//
// As `sudo` it only records its arguments and exits with 0. As `sok`, the sok that a hook entry runs
// (docs/spec/agent-roles.md#session-restart-hook), it does the same.
package main

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
)

func main() {
	// The name is the file name without its program extension, the name by which a command processor runs the program.
	name := filepath.Base(os.Args[0])
	name = strings.TrimSuffix(name, filepath.Ext(name))
	args := os.Args[1:]
	if log := os.Getenv("SETUP_FIXTURE_LOG"); log != "" {
		file, err := os.OpenFile(log, os.O_APPEND|os.O_CREATE|os.O_WRONLY, 0o644)
		if err != nil {
			fail(2, err.Error())
		}
		_, err = fmt.Fprintf(file, "%s %s\n", name, strings.Join(args, " "))
		if closeErr := file.Close(); err == nil {
			err = closeErr
		}
		if err != nil {
			fail(2, err.Error())
		}
	}
	switch name {
	case "sudo", "sok":
		os.Exit(0)
	case "codex":
		codex(args)
	case "claude":
		claude(args)
	default:
		fail(2, "fixture: unknown command name "+name)
	}
}

// home is the home of the person, os.UserHomeDir: USERPROFILE on Windows and HOME on the other systems.
func home() string {
	folder, err := os.UserHomeDir()
	if err != nil {
		fail(2, err.Error())
	}
	return folder
}

// fail writes the text and a line feed to standard error and exits with the code.
func fail(code int, text string) {
	fmt.Fprintln(os.Stderr, text)
	os.Exit(code)
}

// write replaces the file with the text.
func write(file, text string) {
	if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
		fail(2, err.Error())
	}
}

// quote is the text between double quotes with each backslash and double quote escaped by a backslash, as fixture.sh quotes.
func quote(text string) string {
	return `"` + strings.NewReplacer(`\`, `\\`, `"`, `\"`).Replace(text) + `"`
}

func codex(args []string) {
	file := filepath.Join(home(), ".codex", "fixture-mcp.json")
	if folder := os.Getenv("CODEX_HOME"); folder != "" {
		file = filepath.Join(folder, "fixture-mcp.json")
	}
	line := strings.Join(args, " ")
	switch {
	case line == "mcp get soksak --json":
		data, err := os.ReadFile(file)
		if os.IsNotExist(err) {
			fail(1, "Error: No MCP server named 'soksak' found.")
		}
		if err != nil {
			fail(2, err.Error())
		}
		os.Stdout.Write(data)
	case line == "mcp remove soksak":
		if err := os.Remove(file); err != nil && !os.IsNotExist(err) {
			fail(2, err.Error())
		}
		fmt.Println("Removed global MCP server 'soksak'.")
	case len(args) == 6 && strings.HasPrefix(line, "mcp add soksak -- "):
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			fail(2, err.Error())
		}
		write(file, fmt.Sprintf(`{"name": "soksak", "enabled": true, "transport": {"type": "stdio", "command": %s, "args": [%s]}}`+"\n",
			quote(args[4]), quote(args[5])))
		fmt.Println("Added global MCP server 'soksak'.")
	default:
		fail(2, "fixture: unknown arguments "+line)
	}
}

func claude(args []string) {
	file := filepath.Join(home(), ".claude.json")
	if folder := os.Getenv("CLAUDE_CONFIG_DIR"); folder != "" {
		file = filepath.Join(folder, ".claude.json")
	}
	line := strings.Join(args, " ")
	switch {
	case len(args) == 8 && strings.HasPrefix(line, "mcp add --scope user ") && args[5] == "--":
		if os.Getenv("SETUP_FIXTURE_FAIL") == "add" {
			fail(7, "fixture add refused\nsecond line")
		}
		if os.Getenv("SETUP_FIXTURE_SKIP_WRITE") == "1" {
			os.Exit(0)
		}
		write(file, fmt.Sprintf(`{"mcpServers": {%s: {"type": "stdio", "command": %s, "args": [%s], "env": {}}}}`+"\n",
			quote(args[4]), quote(args[6]), quote(args[7])))
	case strings.HasPrefix(line, "mcp remove --scope user "):
		if os.Getenv("SETUP_FIXTURE_FAIL") == "remove" {
			fail(7, "fixture remove refused\nsecond line")
		}
		write(file, `{"mcpServers": {}}`+"\n")
	default:
		fail(2, "fixture: unknown arguments "+line)
	}
}
