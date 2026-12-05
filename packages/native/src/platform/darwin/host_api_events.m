#include "host_api_events.h"

#include <stdlib.h>
#include "event_ring.h"
#include "activity_observers.h"
#import "observe_objc.h"
#include "main_thread.h"

// The registration of the activity observers and the read of their counts run on the main thread, where the observers deliver their
// notifications (main_thread.h).
void main_sp_observe_activity(void) { hostRunOnMain(^{ sp_observe_activity(); }); }
