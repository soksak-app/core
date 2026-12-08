package host

// The data files of a plugin (docs/spec/native-surfaces.md#data-files): append-only files in files/ of the data folder of the plugin, which
// a view appends to and reads a byte range of through its view calls. F2043 Red: the functions name their form and refuse every call.

import "errors"

// DataFileAppendReply is the answer of dataFileAppend: the byte offset at which the text starts and the size of the file after it.
type DataFileAppendReply struct {
	Offset int64 `json:"offset"`
	Size   int64 `json:"size"`
}

// DataFileReadReply is the answer of dataFileRead: the bytes of the range as text and the size of the file when it read them.
type DataFileReadReply struct {
	Text string `json:"text"`
	Size int64  `json:"size"`
}

var errDataFileNotImplemented = errors.New("data file: not implemented")

// DataFileAppend appends text to the data file name of plugin.
func DataFileAppend(configDir, plugin, name, text string) (DataFileAppendReply, error) {
	return DataFileAppendReply{}, errDataFileNotImplemented
}

// DataFileRemove removes the data file name of plugin; a file that does not exist changes nothing.
func DataFileRemove(configDir, plugin, name string) error {
	return errDataFileNotImplemented
}

// DataFileRead reads the bytes from from up to to of the data file name of plugin.
func DataFileRead(configDir, plugin, name string, from, to int64) (DataFileReadReply, error) {
	return DataFileReadReply{}, errDataFileNotImplemented
}
