package sok

import (
	"bytes"
	"os"
	"path/filepath"
	"testing"
)

// The configuration directory of a run is the value of --config-dir before an argument --, and otherwise the directory that
// SOKSAK_CONFIG_DIR names.
// contract: cli.run.targets-the-configuration-directory-of-its-arguments
func TestTheRunTargetsTheConfigurationDirectoryOfItsArguments(t *testing.T) {
	t.Setenv(ConfigDirVariable, "/env/config")
	cases := []struct {
		args []string
		want string
	}{
		{[]string{"plugin", "list", "--config-dir", "/a"}, "/a"},
		{[]string{"--config-dir=/b", "plugin", "list"}, "/b"},
		{[]string{"plugin", "--", "--config-dir", "/c"}, "/env/config"},
		{[]string{"plugin", "list", "--config-dir"}, "/env/config"},
	}
	for _, c := range cases {
		if got, err := targetConfigDir(c.args, Options{Identifier: "com.soksak.test"}); err != nil || got != c.want {
			t.Errorf("targetConfigDir(%q) = %q, %v; want %q", c.args, got, err, c.want)
		}
	}
}

// The standard error of a command passes to its stream whole, and the record keeps its first line.
// contract: cli.run.keeps-the-first-line-of-the-standard-error
func TestTheFirstLineOfTheStandardErrorIsKept(t *testing.T) {
	var stream bytes.Buffer
	captured := &firstLine{stream: &stream}
	for _, part := range []string{"sok: the window ", "is gone\nusage: sok", " <command>\n"} {
		if _, err := captured.Write([]byte(part)); err != nil {
			t.Fatal(err)
		}
	}
	if string(captured.text) != "sok: the window is gone" {
		t.Fatalf("first line = %q", captured.text)
	}
	if stream.String() != "sok: the window is gone\nusage: sok <command>\n" {
		t.Fatalf("stream = %q", stream.String())
	}
}

// The sok of the application of SOKSAK_CONFIG_DIR is the sok beside the executable of its endpoint.json: none without
// endpoint.json or without a sok in that folder, and an error for an endpoint.json without an executable.
// contract: cli.run.application-sok-is-beside-the-endpoint-executable
func TestTheApplicationSokIsTheSokBesideTheExecutableOfTheEndpoint(t *testing.T) {
	config := t.TempDir()
	if running, target, err := handoffTarget(config); err != nil || running != "" || target != "" {
		t.Fatalf("handoffTarget without endpoint.json = %q, %q, %v", running, target, err)
	}
	file := filepath.Join(config, "endpoint.json")
	if err := os.WriteFile(file, []byte(`{"transport":"unix"}`), 0o600); err != nil {
		t.Fatal(err)
	}
	if _, _, err := handoffTarget(config); err == nil || err.Error() != file+" has no executable" {
		t.Fatalf("handoffTarget without an executable = %v", err)
	}
	bin, err := filepath.EvalSymlinks(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(file, []byte(`{"executable":"`+filepath.Join(bin, "soksak")+`"}`), 0o600); err != nil {
		t.Fatal(err)
	}
	if running, target, err := handoffTarget(config); err != nil || target != "" {
		t.Fatalf("handoffTarget without a sok = %q, %q, %v", running, target, err)
	}
	if err := os.WriteFile(filepath.Join(bin, "sok"), []byte("#!/bin/sh\n"), 0o700); err != nil {
		t.Fatal(err)
	}
	running, target, err := handoffTarget(config)
	if err != nil || target != filepath.Join(bin, "sok") || running == "" || running == target {
		t.Fatalf("handoffTarget = %q, %q, %v; want the running sok and %q", running, target, err, filepath.Join(bin, "sok"))
	}
	t.Setenv(ConfigDirVariable, config)
	if !configFromEnvironment([]string{"plugin", "list"}) {
		t.Fatal("a run without --config-dir does not take the directory of SOKSAK_CONFIG_DIR")
	}
	if configFromEnvironment([]string{"plugin", "list", "--config-dir", config}) {
		t.Fatal("a directory of --config-dir hands nothing to another sok")
	}
}
