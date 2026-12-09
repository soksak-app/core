// Checks the JSON writer of the native library (json_write.h): a value that JSON cannot carry is refused with the path of its first
// such part and raises no exception, and a value that JSON carries is written as NSJSONSerialization writes it
// (docs/spec/native-surfaces.md#view-surfaces, view channel item 8).
#import <Foundation/Foundation.h>
#include <math.h>
#include <stdio.h>
#import "json_write.h"

static int failures = 0;

static void check(BOOL condition, NSString *message) {
    fprintf(condition ? stdout : stderr, "%s: %s\n", condition ? "PASS" : "FAIL", message.UTF8String);
    if (!condition) failures++;
}

// The reason that sp_json_data gives for value, or a failure text when it raises an exception or writes the value.
static NSString *refusalOf(id value, NSJSONWritingOptions options) {
    NSString *reason = nil;
    NSData *data = nil;
    @try {
        data = sp_json_data(value, options, &reason);
    } @catch (NSException *exception) {
        return [NSString stringWithFormat:@"raised %@: %@", exception.name, exception.reason];
    }
    if (data) return [NSString stringWithFormat:@"wrote %@", [[[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding] autorelease]];
    return reason;
}

int main(void) { @autoreleasepool {
    NSString *reason = refusalOf(@{ @"message": @{ @"params": @{ @"payload": @{ @"value": @(INFINITY) } } } }, 0);
    check([reason isEqual:@"message.params.payload.value is Infinity"],
        [NSString stringWithFormat:@"an infinite number is refused with its path: %@", reason]);
    reason = refusalOf(@{ @"rows": @[ @{ @"x": @1 }, @{ @"x": @(-INFINITY) } ] }, 0);
    check([reason isEqual:@"rows[1].x is -Infinity"], [NSString stringWithFormat:@"a number in a list is named by its index: %@", reason]);
    reason = refusalOf(@[ @(NAN) ], 0);
    check([reason isEqual:@"[0] is NaN"], [NSString stringWithFormat:@"NaN in a root list is refused: %@", reason]);
    reason = refusalOf(@(NAN), NSJSONWritingFragmentsAllowed);
    check([reason isEqual:@"the value is NaN"], [NSString stringWithFormat:@"a root number is named the value: %@", reason]);
    reason = refusalOf([NSDecimalNumber notANumber], NSJSONWritingFragmentsAllowed);
    check([reason isEqual:@"the value is NaN"], [NSString stringWithFormat:@"a decimal number that is not a number is NaN: %@", reason]);
    reason = refusalOf(@{ @"at": [NSDate dateWithTimeIntervalSince1970:0] }, 0);
    check([reason hasPrefix:@"at is a value of the class "] && [reason hasSuffix:@", which JSON cannot write"],
        [NSString stringWithFormat:@"a date is refused with its class: %@", reason]);
    reason = refusalOf(@{ @1: @"one" }, 0);
    check([reason hasPrefix:@"the value has a key of the class "],
        [NSString stringWithFormat:@"a key that is not a text is refused: %@", reason]);
    reason = refusalOf(@"text", 0);
    check([reason hasPrefix:@"the value is a value of the class "] && [reason hasSuffix:@"which is not a JSON object or array"],
        [NSString stringWithFormat:@"a root text without fragments is refused: %@", reason]);

    NSDictionary *plain = @{ @"a": @[ @1, @2.5, @YES, NSNull.null, @"x" ] };
    reason = refusalOf(plain, NSJSONWritingSortedKeys);
    check([reason isEqual:@"wrote {\"a\":[1,2.5,true,null,\"x\"]}"], [NSString stringWithFormat:@"a JSON value is written: %@", reason]);
    check(sp_json_refusal(plain) == nil, @"a JSON value has no refusal");
    check(sp_json_data(@{ @"v": @(INFINITY) }, 0, NULL) == nil, @"a refusal without a reason pointer returns nil");

    if (failures) fprintf(stderr, "%d failures\n", failures);
    return failures ? 1 : 0;
}}
