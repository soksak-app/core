// The JSON writer that refuses a value JSON cannot carry instead of raising the exception of NSJSONSerialization.
#import "json_write.h"
#include <math.h>

// A part of the value, as its place in the part that holds it: a member by key, or an item of a list by index. The root has no parent.
// The places of a walk stand on its stack, so a walk that refuses nothing makes no text (F2199).
typedef struct Place {
    const struct Place *parent;
    NSString *key;
    NSUInteger index;
} Place;

static void appendPath(NSMutableString *path, const Place *place) {
    if (!place->parent) return;
    appendPath(path, place->parent);
    if (!place->key) [path appendFormat:@"[%lu]", (unsigned long)place->index];
    else [path appendFormat:path.length > 0 ? @".%@" : @"%@", place->key];
}

static NSString *named(const Place *place) {
    NSMutableString *path = [NSMutableString string];
    appendPath(path, place);
    return path.length > 0 ? path : @"the value";
}

static NSString *refusalAt(id value, const Place *place) {
    if (value == nil) return [NSString stringWithFormat:@"%@ is nil, which JSON cannot write", named(place)];
    if ([value isKindOfClass:NSString.class] || [value isKindOfClass:NSNull.class]) return nil;
    if ([value isKindOfClass:NSNumber.class]) {
        // A boolean and an integer read as finite doubles; a decimal number that is not a number reads as NaN.
        double number = [(NSNumber *)value doubleValue];
        if (isnan(number)) return [NSString stringWithFormat:@"%@ is NaN", named(place)];
        if (isinf(number)) return [NSString stringWithFormat:@"%@ is %@", named(place), number > 0 ? @"Infinity" : @"-Infinity"];
        return nil;
    }
    if ([value isKindOfClass:NSArray.class]) {
        NSUInteger index = 0;
        for (id item in (NSArray *)value) {
            NSString *reason = refusalAt(item, &(Place){ place, nil, index });
            if (reason) return reason;
            index++;
        }
        return nil;
    }
    if ([value isKindOfClass:NSDictionary.class]) {
        for (id key in (NSDictionary *)value) {
            if (![key isKindOfClass:NSString.class]) {
                return [NSString stringWithFormat:@"%@ has a key of the class %@, which JSON cannot write", named(place),
                    NSStringFromClass([key class])];
            }
            NSString *reason = refusalAt([(NSDictionary *)value objectForKey:key], &(Place){ place, key, 0 });
            if (reason) return reason;
        }
        return nil;
    }
    return [NSString stringWithFormat:@"%@ is a value of the class %@, which JSON cannot write", named(place),
        NSStringFromClass([value class])];
}

NSString *sp_json_refusal(id value) {
    return refusalAt(value, &(Place){ NULL, nil, 0 });
}

NSData *sp_json_data(id value, NSJSONWritingOptions options, NSString **reason) {
    NSString *refused = sp_json_refusal(value);
    if (!refused && !(options & NSJSONWritingFragmentsAllowed) && ![value isKindOfClass:NSDictionary.class] &&
        ![value isKindOfClass:NSArray.class]) {
        refused = [NSString stringWithFormat:@"the value is a value of the class %@, which is not a JSON object or array",
            NSStringFromClass([value class])];
    }
    if (refused) {
        if (reason) *reason = refused;
        return nil;
    }
    NSError *error = nil;
    NSData *data = nil;
    @try {
        data = [NSJSONSerialization dataWithJSONObject:value options:options error:&error];
    } @catch (NSException *exception) { // silent: the reason of the exception is the reason that the caller receives.
        if (reason) *reason = exception.reason ?: exception.name;
        return nil;
    }
    if (!data && reason) *reason = error.localizedDescription ?: @"the JSON writer gave no data and no error";
    return data;
}
