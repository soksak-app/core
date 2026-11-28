package pagewire

import "errors"

// WindowMatcher is a stub of the matcher of a window. It is replaced by the matcher of the window in the next change.
type WindowMatcher struct{}

// NewWindowMatcher is not implemented yet.
func NewWindowMatcher(start *Case, kase Case) (*WindowMatcher, error) {
	return nil, errors.New("not implemented")
}

// Check is not implemented yet.
func (m *WindowMatcher) Check(line []byte) string { return "not implemented" }

// Ready is not implemented yet.
func (m *WindowMatcher) Ready(index int) bool { return false }

// Finish is not implemented yet.
func (m *WindowMatcher) Finish() string { return "not implemented" }
