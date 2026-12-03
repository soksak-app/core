//go:build linux

package linux

// The activity that the host holds while a connection of its endpoint is open (connection_activity.h).

var spConnectionActivityHold func(held bool)

func init() { bind("sp_connection_activity_hold", &spConnectionActivityHold) }

// HoldConnectionActivity holds or releases the activity; a call that requests the current state changes nothing.
func (implementation) HoldConnectionActivity(held bool) error {
	spConnectionActivityHold(held)
	return nil
}
