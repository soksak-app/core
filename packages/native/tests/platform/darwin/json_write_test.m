// Checks the JSON writer of the native library (json_write.h): a value that JSON cannot carry is refused with the path of its first
// such part and raises no exception, and a value that JSON carries is written as NSJSONSerialization writes it
// (docs/spec/native-surfaces.md#view-surfaces, view channel item 8).
#import <Foundation/Foundation.h>
#include <math.h>
#include <objc/runtime.h>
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

// The number of texts that the format constructor of NSString makes, which is how the writer makes the path of a refusal.
static NSUInteger formatted = 0;

static NSString *countedFormat(Class self, SEL command, NSString *format, ...) {
    (void)command;
    formatted++;
    va_list arguments;
    va_start(arguments, format);
    NSString *text = [[[self alloc] initWithFormat:format arguments:arguments] autorelease];
    va_end(arguments);
    return text;
}

// The texts that sp_json_refusal makes for value.
static NSUInteger textsFor(id value) {
    Method method = class_getClassMethod(NSString.class, @selector(stringWithFormat:));
    IMP original = method_setImplementation(method, (IMP)countedFormat);
    formatted = 0;
    (void)sp_json_refusal(value);
    NSUInteger made = formatted;
    method_setImplementation(method, original);
    return made;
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

    // A path is made for a refusal alone: a window posts large values, such as a screen of cells, many times a second (F2199).
    NSMutableArray *rows = [NSMutableArray array];
    for (NSUInteger row = 0; row < 100; row++) [rows addObject:@{ @"cell": @{ @"ch": @"x", @"width": @1 } }];
    NSUInteger made = textsFor(@{ @"rows": rows });
    check(made == 0, [NSString stringWithFormat:@"a value that JSON carries makes no path: %lu texts", (unsigned long)made]);
    [rows addObject:@{ @"cell": @{ @"width": @(NAN) } }];
    made = textsFor(@{ @"rows": rows });
    check(made > 0, @"the count sees the path of a refusal");
    reason = sp_json_refusal(@{ @"rows": rows });
    check([reason isEqual:@"rows[100].cell.width is NaN"], [NSString stringWithFormat:@"a refusal after many values names its path: %@", reason]);

    if (failures) fprintf(stderr, "%d failures\n", failures);
    return failures ? 1 : 0;
}}
