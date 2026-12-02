// Private Foundation declarations that this library uses.
// List and conditions of use: docs/operations/private-native-apis.md
#import <Foundation/Foundation.h>

// The extensions of the system. Foundation exports no symbol of the class, so the caller looks it up by its name and sends the
// message to the class it found; the declaration only names the method. WebKit watches the extensions of the extension points com.apple.services and com.apple.ui-services with it
// (ServicesController of WebKit) and queries the sharing services one second after each call of the completion.
@interface NSExtension : NSObject
// Calls completion on a queue of its own with the extensions that match attributes now, and again each time the extensions of the
// system change. Returns the request of the matching.
+ (id)beginMatchingExtensionsWithAttributes:(NSDictionary *)attributes completion:(void (^)(NSArray *extensions, NSError *error))completion;
@end
