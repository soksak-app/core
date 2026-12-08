package sok

// The user PATH registration of a system that keeps the PATH of the user in a variable apart from the shells, the value Path of
// HKCU\Environment on Windows (docs/spec/cli.md#user-path-registration): the folder of the registered sok is an entry of the
// variable, the record lists the entries that the registration added, and no link or startup file is written.

import (
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"

	"github.com/soksak-app/core/packages/sok/go/src/platform"
)

// userPathEntries splits the value of the variable into its entries; an empty value has none.
func userPathEntries(value string) []string {
	if value == "" {
		return nil
	}
	return strings.Split(value, string(os.PathListSeparator))
}

// listedEntry reports whether entry names one of the folders, compared as the system compares names, without regard to case.
func listedEntry(entry string, folders []string) bool {
	return slices.ContainsFunc(folders, func(folder string) bool { return strings.EqualFold(entry, folder) })
}

// userPathVariableRemains reports whether the variable still holds an entry that the record lists.
func userPathVariableRemains(variable platform.UserPathVariable, entries []string) (bool, error) {
	value, _, _, err := variable.Read()
	if err != nil {
		return false, err
	}
	return slices.ContainsFunc(userPathEntries(value), func(entry string) bool { return listedEntry(entry, entries) }), nil
}

// rewriteUserPathVariable removes from the variable the entries that the record lists except keep, appends keep when it is no
// entry yet and keep is not empty, and writes the value with its kind of expansion when it changed; an absent value is created
// as one that expands references.
func rewriteUserPathVariable(variable platform.UserPathVariable, listed []string, keep string) (bool, error) {
	value, expands, present, err := variable.Read()
	if err != nil {
		return false, err
	}
	if !present {
		expands = true
	}
	entries := []string{}
	found := false
	for _, entry := range userPathEntries(value) {
		switch {
		case keep != "" && strings.EqualFold(entry, keep):
			if !found {
				entries = append(entries, entry)
			}
			found = true
		case !listedEntry(entry, listed):
			entries = append(entries, entry)
		}
	}
	if keep != "" && !found {
		entries = append(entries, keep)
	}
	rewritten := strings.Join(entries, string(os.PathListSeparator))
	if present && rewritten == value || !present && rewritten == "" {
		return false, nil
	}
	return true, variable.Write(rewritten, expands)
}

// disableUserPathVariable removes the listed entries from the variable and from the record.
func disableUserPathVariable(variable platform.UserPathVariable, files userPathFiles, record userPathRecord) (bool, error) {
	changed, err := rewriteUserPathVariable(variable, record.Path.Entries, "")
	if err != nil || len(record.Path.Entries) == 0 {
		return changed, err
	}
	record.Path.Entries = nil
	return true, writeUserPathRecord(files.record, record)
}

// enableUserPathVariable appends the folder of the registered sok to the variable when no working sok is on the PATH of the
// environment, removes the entries that the record lists for another folder, and lists the folder in the record.
func enableUserPathVariable(system platform.Platform, variable platform.UserPathVariable, files userPathFiles, record userPathRecord,
	environment AgentEnvironment, executable string) (bool, error) {
	first, err := pathExecutable(system, environment)
	if err != nil || first != "" {
		return false, err
	}
	canonical, err := filepath.EvalSymlinks(executable)
	if err != nil {
		return false, fileError(executable, err)
	}
	if err := system.RegisteredSok(canonical); err != nil {
		return false, err
	}
	info, err := os.Stat(canonical)
	if err != nil {
		return false, fileError(canonical, err)
	}
	runs, err := system.ExecutableFile(canonical, info)
	if err != nil {
		return false, fileError(canonical, err)
	}
	name, err := system.ProgramName(canonical)
	if err != nil {
		return false, err
	}
	if !runs || name != "sok" {
		return false, fmt.Errorf("%s: expected an executable sok", canonical)
	}
	if err := RequireWritableVolume(canonical); err != nil {
		return false, err
	}
	folder := filepath.Dir(canonical)
	changed, err := rewriteUserPathVariable(variable, record.Path.Entries, folder)
	if err != nil {
		return changed, err
	}
	if !slices.Equal(record.Path.Entries, []string{folder}) {
		record.Path.Entries = []string{folder}
		if err := writeUserPathRecord(files.record, record); err != nil {
			return changed, err
		}
		changed = true
	}
	return changed, nil
}
