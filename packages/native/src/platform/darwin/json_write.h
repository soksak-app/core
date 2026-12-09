// The JSON writer of the native library for values that a page, a script result, the system or another process gives.
// NSJSONSerialization throws an exception for a value that JSON cannot write, such as NaN, Infinity or a date, even when the
// caller passes an error pointer, so each such write goes through this writer, which refuses the value with the path of its
// first part that JSON cannot write (docs/spec/native-surfaces.md#view-surfaces, view channel item 8).
#import <Foundation/Foundation.h>

// The reason that JSON cannot carry value, or nil when it can. The reason names the path of the first part of value that JSON
// cannot write from the root of value, as `a.b[2]` or `the value` for the root itself, with the number (`a.b is NaN`, `is
// Infinity` or `is -Infinity`) or with the class of the part (`a.b is a value of the class NSDate, which JSON cannot write`).
NSString *sp_json_refusal(id value);

// The JSON data of value, or nil with the reason in *reason when reason is not NULL. A root that is neither a dictionary nor an
// array is refused unless options allow fragments. The call raises no exception.
NSData *sp_json_data(id value, NSJSONWritingOptions options, NSString **reason);
