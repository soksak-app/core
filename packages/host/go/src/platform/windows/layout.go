//go:build windows

package windows

import "github.com/soksak-app/core/packages/host/go/src/platform"

// ObserveLayout registers an observer that no transaction calls: the platform has no layout transaction, because BeginLayout
// refuses each one, so no preparation starts and no transaction ends.
func (implementation) ObserveLayout(_, _ func(platform.Window)) error {
	return nil
}

// WatchLayoutEnds has nothing to watch: the platform has no layout transaction.
func (implementation) WatchLayoutEnds(func(platform.Window)) error {
	return nil
}
