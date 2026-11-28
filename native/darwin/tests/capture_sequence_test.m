// The sequence rules of a document capture: the minimum every is one display frame of the window's display, and an every below it
// is refused with the minimum it read (docs/spec/native-surfaces.md#region-capture).
#import "support/capture_sequence.m"

static int failures;
static void check(BOOL ok, const char *label) {
    fprintf(stderr, "%s: %s\n", ok ? "PASS" : "FAIL", label);
    if (!ok) failures++;
}

int main(void) { @autoreleasepool {
    fprintf(stderr, "START: native capture sequence rules\n");
    check(fabs(captureSequenceMinimumMilliseconds(60.0) - 1000.0 / 60.0) < 1e-9,
        "the minimum of a 60 Hz display is one display frame of 1000/60 ms");
    check(fabs(captureSequenceMinimumMilliseconds(120.0) - 1000.0 / 120.0) < 1e-9,
        "the minimum of a 120 Hz display is one display frame of 1000/120 ms");
    check(captureSequenceMinimumMilliseconds(0.0) == 0.0,
        "a display that reports no refresh rate has no minimum, so every is refused");
    check(captureSequenceMinimumMilliseconds(NAN) == 0.0,
        "a display that reports NAN has no minimum, so every is refused");
    NSString *text = captureSequenceRefusalText(5.0, 1000.0 / 60.0);
    check([text containsString:@"5 ms"] && [text containsString:@"16.667 ms"],
        "the refusal of an every of 5 ms names the every and the minimum of 16.667 ms that it read");
    fprintf(stderr, "%s: native capture sequence rules, %d failures\n", failures ? "FAIL" : "PASS", failures);
    return failures ? 1 : 0;
} }
