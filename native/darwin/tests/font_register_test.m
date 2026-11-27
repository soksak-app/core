#import <Foundation/Foundation.h>
#import <CoreText/CoreText.h>

#import "font_register.h"

// Usage: font_register_test <path of a TrueType font file whose PostScript name is JetBrainsMono-Regular>.
// The test reads the file into memory, registers its bytes, then reads the face by its PostScript name and the advance of M,
// which is 600 of 1000 units, so the face is drawn and not a fallback.
static void check(BOOL condition, NSString *message) {
    if (!condition) {
        NSLog(@"FAIL: %@", message);
        exit(1);
    }
    NSLog(@"PASS: %@", message);
}

int main(int argc, const char *argv[]) {
    @autoreleasepool {
        if (argc != 2) {
            fprintf(stderr, "usage: font_register_test <font file>\n");
            return 2;
        }
        NSData *file = [NSData dataWithContentsOfFile:[NSString stringWithUTF8String:argv[1]]];
        check(file != nil && file.length > 0, @"the font file is read");
        char error[512] = "";
        check(sp_font_register_data(file.bytes, file.length, error, sizeof error),
              [NSString stringWithFormat:@"the bytes register (%s)", error]);
        check(sp_font_register_data(file.bytes, file.length, error, sizeof error),
              @"a second registration of the same bytes succeeds");
        check(!sp_font_register_data(NULL, 0, error, sizeof error) && strlen(error) > 0,
              @"empty data is refused with a reason");

        CTFontRef font = CTFontCreateWithName(CFSTR("JetBrainsMono-Regular"), 100, NULL);
        check(font != NULL, @"the face JetBrainsMono-Regular resolves");
        CFStringRef name = CTFontCopyPostScriptName(font);
        check([(__bridge NSString *)name isEqualToString:@"JetBrainsMono-Regular"], [NSString stringWithFormat:@"the resolved face is %@", name]);
        CFRelease(name);

        UniChar character = 'M';
        CGGlyph glyph = 0;
        check(CTFontGetGlyphsForCharacters(font, &character, &glyph, 1), @"M has a glyph");
        CGSize advance = CGSizeZero;
        CTFontGetAdvancesForGlyphs(font, kCTFontOrientationHorizontal, &glyph, &advance, 1);
        check(fabs(advance.width - 60.0) < 0.01, [NSString stringWithFormat:@"the advance of M at 100 pt is %.2f, want 60", advance.width]);
        CFRelease(font);
    }
    return 0;
}
