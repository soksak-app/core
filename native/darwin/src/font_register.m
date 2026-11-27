#import <Foundation/Foundation.h>
#import <CoreText/CoreText.h>

#import "font_register.h"

// Writes text into the caller's buffer as a NUL-terminated string of at most size bytes.
static void copy_error(NSString *text, char *error, size_t size) {
    if (error == NULL || size == 0) {
        return;
    }
    const char *utf8 = [text UTF8String];
    strlcpy(error, utf8 != NULL ? utf8 : "", size);
}

bool sp_font_register_data(const void *bytes, size_t length, char *error, size_t error_size) {
    if (bytes == NULL || length == 0) {
        copy_error(@"the font data is empty", error, error_size);
        return false;
    }
    // CFDataCreate copies the bytes, so the font outlives the caller's buffer.
    CFDataRef data = CFDataCreate(kCFAllocatorDefault, bytes, (CFIndex)length);
    if (data == NULL) {
        copy_error(@"the font data copy failed", error, error_size);
        return false;
    }
    CGDataProviderRef provider = CGDataProviderCreateWithCFData(data);
    CFRelease(data);
    CGFontRef font = provider != NULL ? CGFontCreateWithDataProvider(provider) : NULL;
    if (provider != NULL) {
        CGDataProviderRelease(provider);
    }
    if (font == NULL) {
        copy_error(@"the data is not a font", error, error_size);
        return false;
    }
    CFErrorRef failure = NULL;
    bool registered = CTFontManagerRegisterGraphicsFont(font, &failure);
    CGFontRelease(font);
    if (registered) {
        if (failure != NULL) {
            CFRelease(failure);
        }
        return true;
    }
    // A font that is already registered is the success of an earlier registration, so the call is idempotent.
    if (failure != NULL && CFErrorGetDomain(failure) == kCTFontManagerErrorDomain &&
        CFErrorGetCode(failure) == kCTFontManagerErrorAlreadyRegistered) {
        CFRelease(failure);
        return true;
    }
    NSString *text = failure != NULL ? [(__bridge NSError *)failure localizedDescription] : @"the font is not registered";
    copy_error(text, error, error_size);
    if (failure != NULL) {
        CFRelease(failure);
    }
    return false;
}
