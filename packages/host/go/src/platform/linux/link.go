//go:build linux

package linux

// The link opening of the native library (host_api_link.h): the OpenURI portal of the XDG desktop portal opens a URL with the
// handler of its scheme. The call runs on the main thread.

import "errors"

var mainSpLinkOpen func(url string) *byte

func init() { bind("main_sp_link_open", &mainSpLinkOpen) }

// OpenLink opens a URL in the default application of the person for its scheme.
func (implementation) OpenLink(url string) error {
	if err := withoutNul("link URL", url); err != nil {
		return err
	}
	if failure := mainSpLinkOpen(url); failure != nil {
		return errors.New(ownedText(failure))
	}
	return nil
}
