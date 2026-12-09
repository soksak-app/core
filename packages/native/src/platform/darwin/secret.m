#import <Foundation/Foundation.h>
#import <Security/Security.h>
#import "secret.h"
#import "json_write.h"
#import "application_log.h"

// The keychain calls run in Security.framework, which needs no cgo: the Go host and the mygo adapter reach them through their
// native bindings, because the mygo application must build with CGO_ENABLED=0 (docs/spec/hosts.md#platform-interface).
// They run on the calling thread: the SecItem functions are safe on any thread and wait for the security daemon, so a call on the
// main thread would hold every callback of the main thread for that wait.

static char *json(NSDictionary *value) {
    NSString *refusal = nil;
    NSData *data = sp_json_data(value, 0, &refusal);
    if (!data) {
        sp_log_error("secret", [NSString stringWithFormat:@"the reply is not JSON: %@", refusal].UTF8String);
        return NULL;
    }
    char *result = malloc(data.length + 1);
    if (!result) {
        sp_log_error("secret", "the reply could not be allocated");
        return NULL;
    }
    memcpy(result, data.bytes, data.length);
    result[data.length] = 0;
    return result;
}

static char *errorResult(NSString *account, OSStatus status) {
    CFStringRef message = SecCopyErrorMessageString(status, NULL);
    NSString *reason = [NSString stringWithFormat:@"keychain account %@: %@ (%d)", account,
                        message ? (__bridge NSString *)message : @"unknown error", (int)status];
    if (message) CFRelease(message);
    sp_log_error("secret", reason.UTF8String);
    return json(@{ @"status": @"error", @"error": reason });
}

static NSDictionary *query(const char *service, const char *account) {
    return @{
        (__bridge id)kSecClass: (__bridge id)kSecClassGenericPassword,
        (__bridge id)kSecAttrService: [NSString stringWithUTF8String:service],
        (__bridge id)kSecAttrAccount: [NSString stringWithUTF8String:account],
    };
}

char *sp_secret_set(const char *service, const char *account, const unsigned char *value, size_t length) {
    NSData *data = [NSData dataWithBytes:value length:length];
    NSDictionary *item = query(service, account);
    OSStatus status = SecItemUpdate((__bridge CFDictionaryRef)item,
                                    (__bridge CFDictionaryRef)@{ (__bridge id)kSecValueData: data });
    if (status == errSecItemNotFound) {
        NSMutableDictionary *added = [item mutableCopy];
        added[(__bridge id)kSecValueData] = data;
        status = SecItemAdd((__bridge CFDictionaryRef)added, NULL);
    }
    if (status != errSecSuccess) return errorResult([NSString stringWithUTF8String:account], status);
    return json(@{ @"status": @"ok" });
}

char *sp_secret_get(const char *service, const char *account) {
    NSMutableDictionary *search = [query(service, account) mutableCopy];
    search[(__bridge id)kSecReturnData] = @YES;
    search[(__bridge id)kSecMatchLimit] = (__bridge id)kSecMatchLimitOne;
    CFTypeRef found = NULL;
    OSStatus status = SecItemCopyMatching((__bridge CFDictionaryRef)search, &found);
    if (status == errSecItemNotFound) return json(@{ @"status": @"absent" });
    if (status != errSecSuccess || !found) {
        if (found) CFRelease(found);
        return errorResult([NSString stringWithUTF8String:account], status);
    }
    NSData *data = [NSData dataWithData:(__bridge NSData *)found];
    CFRelease(found);
    return json(@{ @"status": @"ok", @"value": [data base64EncodedStringWithOptions:0] });
}

char *sp_secret_delete(const char *service, const char *account) {
    OSStatus status = SecItemDelete((__bridge CFDictionaryRef)query(service, account));
    if (status == errSecItemNotFound) status = errSecSuccess;
    if (status != errSecSuccess) return errorResult([NSString stringWithUTF8String:account], status);
    return json(@{ @"status": @"ok" });
}
