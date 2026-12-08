package host

// The tab files of a view surface (docs/spec/native-surfaces.md#data-files): data files that live as long as the tab state of their surface,
// in tab-files/<surface name>/ of the configuration directory, which core removes on the paths that remove the entry of the surface from
// tab-state.json (docs/spec/projects.md#persistence). F2043 Red: the functions name their form and refuse every call.

import "fmt"

// TabFileAppend appends text to the tab file name of surface and answers {offset, size}.
func TabFileAppend(configDir, surface, name, text string) (DataFileAppendReply, error) {
	return DataFileAppendReply{}, fmt.Errorf("tab file %s of %s in %s: appending %d bytes is not implemented", name, surface, configDir, len(text))
}

// TabFileRead reads the bytes from from up to to of the tab file name of surface and answers {text, size}.
func TabFileRead(configDir, surface, name string, from, to int64) (DataFileReadReply, error) {
	return DataFileReadReply{}, fmt.Errorf("tab file %s of %s in %s: reading %d to %d is not implemented", name, surface, configDir, from, to)
}

// TabFileRemove removes the tab file name of surface; a file that does not exist changes nothing.
func TabFileRemove(configDir, surface, name string) error {
	return fmt.Errorf("tab file %s of %s in %s: removing is not implemented", name, surface, configDir)
}
