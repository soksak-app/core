// The JSON writer that refuses a value JSON cannot carry instead of raising the exception of NSJSONSerialization.
#import "json_write.h"
#include <math.h>

static NSString *named(NSString *path) {
    return path.length > 0 ? path : @"the value";
}

static NSString *refusalAt(id value, NSString *path) {
    if (value == nil) return [NSString stringWithFormat:@"%@ is nil, which JSON cannot write", named(path)];
    if ([value isKindOfClass:NSString.class] || [value isKindOfClass:NSNull.class]) return nil;
    if ([value isKindOfClass:NSNumber.class]) {
        // A boolean and an integer read as finite doubles; a decimal number that is not a number reads as NaN.
        double number = [(NSNumber *)value doubleValue];
        if (isnan(number)) return [NSString stringWithFormat:@"%@ is NaN", named(path)];
        if (isinf(number)) return [NSString stringWithFormat:@"%@ is %@", named(path), number > 0 ? @"Infinity" : @"-Infinity"];
        return nil;
    }
    if ([value isKindOfClass:NSArray.class]) {
        NSUInteger index = 0;
        for (id item in (NSArray *)value) {
            NSString *reason = refusalAt(item, [NSString stringWithFormat:@"%@[%lu]", path, (unsigned long)index]);
            if (reason) return reason;
            index++;
        }
        return nil;
    }
    if ([value isKindOfClass:NSDictionary.class]) {
        for (id key in (NSDictionary *)value) {
            if (![key isKindOfClass:NSString.class]) {
                return [NSString stringWithFormat:@"%@ has a key of the class %@, which JSON cannot write", named(path),
                    NSStringFromClass([key class])];
            }
            NSString *child = path.length > 0 ? [NSString stringWithFormat:@"%@.%@", path, key] : key;
            NSString *reason = refusalAt([(NSDictionary *)value objectForKey:key], child);
            if (reason) return reason;
        }
        return nil;
    }
    return [NSString stringWithFormat:@"%@ is a value of the class %@, which JSON cannot write", named(path),
        NSStringFromClass([value class])];
}

NSString *sp_json_refusal(id value) {
    return refusalAt(value, @"");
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
