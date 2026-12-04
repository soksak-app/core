package platform

// Wording of file errors (docs/spec/cli.md): the sok and the implementations of the operating systems write the failure of a file
// operation in one form, as file_error of the Rust sok does.

import (
	"errors"
	"io/fs"
	"syscall"
	"unicode"
	"unicode/utf8"
)

// FileError writes the failure of a file operation on path as "<path>: <reason>". The reason is the text of the error, and the
// text of an operating system error starts with a lowercase letter, which the texts of Windows do not. It wraps the error, so
// checks such as errors.Is(err, fs.ErrNotExist) keep working.
func FileError(path string, err error) error {
	var pathErr *fs.PathError
	if errors.As(err, &pathErr) {
		err = pathErr.Err
	}
	return &fileError{path: path, err: err}
}

type fileError struct {
	path string
	err  error
}

func (e *fileError) Error() string {
	if errno, ok := e.err.(syscall.Errno); ok {
		return e.path + ": " + lowerFirst(errno.Error())
	}
	return e.path + ": " + e.err.Error()
}

func (e *fileError) Unwrap() error { return e.err }

// Reason is the reason text of an error: for an operating system error its text with a lowercase first letter, and otherwise the
// text of the error itself.
func Reason(err error) string {
	var errno syscall.Errno
	if errors.As(err, &errno) {
		return lowerFirst(errno.Error())
	}
	return err.Error()
}

// lowerFirst writes text with a lowercase first letter; an empty text has no letter to change.
func lowerFirst(text string) string {
	first, size := utf8.DecodeRuneInString(text)
	if size == 0 {
		return text
	}
	return string(unicode.ToLower(first)) + text[size:]
}
