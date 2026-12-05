package platform

// ImageTokenCause is a token whose decoding fails with a cause that the host writes to the application log, and the line of that
// record after its level and place for the frame identity frame and the sequence of the envelope.
type ImageTokenCause struct {
	Token map[string]any
	Line  func(frame string, sequence int) string
}
