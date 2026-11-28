// The sequence rules of a document capture (docs/spec/native-surfaces.md#region-capture). The minimum every is one display frame of
// the window's display, read from the display at the request, so it follows the refresh rate that the display reports and no fixed
// frame time applies. A display that reports no positive finite refresh rate has no minimum, so every sequence is refused.
#import <Foundation/Foundation.h>
#include <math.h>

// The minimum interval of a sequence in milliseconds for a display that refreshes refreshRate frames per second, or 0 when the
// display reports no positive finite refresh rate.
static inline double captureSequenceMinimumMilliseconds(double refreshRate) {
    if (!isfinite(refreshRate) || refreshRate <= 0.0) return 0.0;
    return 1000.0 / refreshRate;
}

// The refusal of an every below the minimum that the request read: it names both values.
static inline NSString *captureSequenceRefusalText(double every, double minimum) {
    return [NSString stringWithFormat:@"sequence every %g ms is below one display frame of %.3f ms", every, minimum];
}
