// Native smoke test. No windows are ever shown or made key.
#import <AppKit/AppKit.h>
#include <assert.h>
#include <stdbool.h>
#include <stdio.h>

extern bool symphos_output_fullscreen(bool);

static NSWindow *hiddenWindow(NSString *title, NSScreen *screen) {
    NSWindow *w = [[NSWindow alloc] initWithContentRect:NSMakeRect(60, 60, 600, 380)
        styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskResizable
        backing:NSBackingStoreBuffered defer:NO screen:screen];
    w.title = title;
    w.releasedWhenClosed = NO;
    return w;
}

int main(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
        NSArray<NSScreen *> *screens = NSScreen.screens;
        assert(screens.count > 0);
        NSWindow *editor = hiddenWindow(@"Symphos Dev", screens.firstObject);
        NSWindow *output = hiddenWindow(@"Symphos Output", screens.lastObject);
        NSRect before = output.frame, editorFrame = editor.frame, full = output.screen.frame;
        NSWindowStyleMask style = output.styleMask;
        NSWindowLevel level = output.level;
        NSWindowLevel editorLevel = editor.level;
        NSApplicationPresentationOptions options = NSApp.presentationOptions;
        assert(!symphos_output_fullscreen(false));
        NSWindowCollectionBehavior behavior = output.collectionBehavior;
        NSButton *green = [output standardWindowButton:NSWindowZoomButton];
        assert(green.target && green.action == @selector(toggle:));
        [NSApp sendAction:green.action to:green.target from:green];
        assert(symphos_output_fullscreen(false));
        assert(NSEqualRects(full, output.frame));
        if (screens.count > 1) {
            assert(output.collectionBehavior & NSWindowCollectionBehaviorStationary);
            assert(output.collectionBehavior & NSWindowCollectionBehaviorCanJoinAllSpaces);
            assert(output.level > kCGDockWindowLevel && output.level > kCGOverlayWindowLevel);
            assert(output.level == NSScreenSaverWindowLevel);
            output.level = NSNormalWindowLevel;
            assert(symphos_output_fullscreen(true));
            assert(output.level == NSScreenSaverWindowLevel);
            assert(NSEqualRects(full, output.frame));
        } else {
            assert(output.level == level);
        }
        assert(output.styleMask == NSWindowStyleMaskBorderless);
        assert(editor.level == editorLevel && NSApp.presentationOptions == options);
        assert(symphos_output_fullscreen(true));
        assert(!symphos_output_fullscreen(false));
        assert(style == output.styleMask && level == output.level);
        assert(output.collectionBehavior == behavior);
        assert(NSEqualRects(before, output.frame));
        if (screens.count > 1) {
            [output setFrame:editorFrame display:NO];
            assert(symphos_output_fullscreen(true));
            assert(output.level == level && output.collectionBehavior == behavior);
            assert(!symphos_output_fullscreen(false));
            assert(NSEqualRects(editorFrame, output.frame));
        }
        assert(NSEqualRects(editorFrame, editor.frame));
        assert(!editor.isVisible && !output.isVisible);
        printf("Passed on %lu displays, fullscreen %.0fx%.0f pt, restored, no windows shown.\n",
            (unsigned long)screens.count, full.size.width, full.size.height);
    }
}
