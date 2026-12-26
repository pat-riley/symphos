#import <AppKit/AppKit.h>
#include <stdbool.h>
#include <stdint.h>

bool symphos_is_development_bundle(void) {
    return [NSBundle.mainBundle.bundleIdentifier isEqualToString:@"io.github.riley.Symphos.Dev"];
}

void symphos_window_chrome(uint8_t red, uint8_t green, uint8_t blue, bool dark, bool presentation) {
    if (![NSThread isMainThread] || !NSApp) return;
    NSWindow *window = NSApp.mainWindow;
    if (!window || [window isKindOfClass:[NSPanel class]] || [window.title isEqualToString:@"Symphos Output"]) return;

    static __weak NSWindow *styledWindow;
    static uint32_t styledPalette;
    static bool styledPresentation;
    const uint32_t palette = ((uint32_t)red << 24) | ((uint32_t)green << 16)
        | ((uint32_t)blue << 8) | dark;
    if (styledWindow == window && styledPalette == palette && styledPresentation == presentation) return;

    // Let the presentation canvas (including gradients) reach behind the native
    // traffic lights. Restore the usual title-bar inset when returning to the editor.
    NSWindowStyleMask mask = window.styleMask;
    NSWindowStyleMask desired = presentation
        ? mask | NSWindowStyleMaskFullSizeContentView
        : mask & ~NSWindowStyleMaskFullSizeContentView;
    if (mask != desired) window.styleMask = desired;

    // The opaque backing also avoids desktop tint during resize/repaint.
    window.appearance = [NSAppearance appearanceNamed:dark ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua];
    window.backgroundColor = [NSColor colorWithSRGBRed:red / 255.0
                                               green:green / 255.0
                                                blue:blue / 255.0 alpha:1.0];
    window.titlebarAppearsTransparent = YES;
    window.titlebarSeparatorStyle = NSTitlebarSeparatorStyleNone;
    styledWindow = window;
    styledPalette = palette;
    styledPresentation = presentation;
}

// A native fullscreen Space is managed by Mission Control. Keep the audience
// window on its display instead, without changing app-wide presentation options.
@interface SymphosAudience : NSObject
@property(weak) NSWindow *window;
@property NSRect frame;
@property NSWindowStyleMask style;
@property NSWindowCollectionBehavior behavior;
@property NSWindowLevel level;
@property BOOL shadow;
@property BOOL movable;
@property BOOL toggleRequested;
@property BOOL displayChanged;
@property BOOL audienceDisplay;
@property(strong) NSNumber *display;
@end

@implementation SymphosAudience
- (void)toggle:(id)sender {
    self.toggleRequested = YES;
}
- (void)screensChanged:(NSNotification *)notification {
    self.displayChanged = YES;
}
- (void)bind:(NSWindow *)window {
    self.window = window;
    self.toggleRequested = NO;
    self.display = nil;
    self.audienceDisplay = NO;
    // Route the green button through the same path as F and the Mixer.
    window.collectionBehavior = (window.collectionBehavior &
        ~(NSWindowCollectionBehaviorFullScreenPrimary | NSWindowCollectionBehaviorFullScreenAuxiliary)) |
        NSWindowCollectionBehaviorFullScreenNone;
    NSButton *zoom = [window standardWindowButton:NSWindowZoomButton];
    zoom.target = self;
    zoom.action = @selector(toggle:);
}
- (void)restore {
    NSWindow *window = self.window;
    window.level = self.level;
    window.collectionBehavior = self.behavior;
    window.styleMask = self.style;
    window.hasShadow = self.shadow;
    window.movable = self.movable;
    NSScreen *screen = window.screen ?: NSScreen.mainScreen;
    NSRect restored = self.frame;
    if (screen && !NSIntersectsRect(restored, screen.frame)) {
        restored.origin.x = NSMidX(screen.visibleFrame) - NSWidth(restored) / 2;
        restored.origin.y = NSMidY(screen.visibleFrame) - NSHeight(restored) / 2;
    }
    [window setFrame:[window constrainFrameRect:restored toScreen:screen] display:NO];
    [window makeFirstResponder:window.contentView];
    [self bind:window];
}
- (BOOL)update:(BOOL)fullscreen {
    NSWindow *window = self.window;
    if (self.toggleRequested) {
        self.toggleRequested = NO;
        fullscreen = !fullscreen;
    }
    if (!fullscreen) {
        if (self.display) [self restore];
        return NO;
    }
    if (self.display && !self.displayChanged) {
        // AppKit can reset the level when the active Space changes.
        if (self.audienceDisplay && window.level != NSScreenSaverWindowLevel)
            window.level = NSScreenSaverWindowLevel;
        return YES;
    }
    self.displayChanged = NO;
    NSScreen *screen = window.screen;
    if (self.display) {
        // Never follow a disconnected AirPlay display onto the operator's screen.
        screen = nil;
        for (NSScreen *candidate in NSScreen.screens) {
            if ([candidate.deviceDescription[@"NSScreenNumber"] isEqual:self.display]) {
                screen = candidate;
                break;
            }
        }
        if (!screen) {
            [self restore];
            return NO;
        }
    } else {
        if (!screen || (window.styleMask & NSWindowStyleMaskFullScreen)) return NO;
        self.display = screen.deviceDescription[@"NSScreenNumber"];
        self.style = window.styleMask;
        self.behavior = window.collectionBehavior;
        self.frame = window.frame;
        self.level = window.level;
        self.shadow = window.hasShadow;
        self.movable = window.movable;
        window.styleMask = NSWindowStyleMaskBorderless;
        window.hasShadow = NO;
        window.movable = NO;
        [window makeFirstResponder:window.contentView];
    }
    // Only pin across Spaces when the operator still has a separate display.
    BOOL separate = NO;
    for (NSWindow *other in NSApp.windows) {
        if (([other.title isEqualToString:@"Symphos"] || [other.title isEqualToString:@"Symphos Dev"]) &&
            other != window && other.screen && other.screen != screen) {
            separate = YES;
            break;
        }
    }
    // Stationary prevents Exposé movement. The Dock can still appear over
    // menu-level windows during a swipe. Raise only the audience surface.
    self.audienceDisplay = separate;
    window.level = separate ? NSScreenSaverWindowLevel : self.level;
    window.collectionBehavior = separate
        ? NSWindowCollectionBehaviorStationary | NSWindowCollectionBehaviorFullScreenAuxiliary |
            NSWindowCollectionBehaviorCanJoinAllSpaces
        : self.behavior;
    [window setFrame:screen.frame display:NO];
    return YES;
}
@end

bool symphos_output_fullscreen(bool fullscreen) {
    if (![NSThread isMainThread] || !NSApp) return fullscreen;
    static SymphosAudience *audience;
    if (!audience) {
        audience = [SymphosAudience new];
        [NSNotificationCenter.defaultCenter addObserver:audience selector:@selector(screensChanged:)
            name:NSApplicationDidChangeScreenParametersNotification object:nil];
        [NSNotificationCenter.defaultCenter addObserver:audience selector:@selector(screensChanged:)
            name:NSWindowDidChangeScreenNotification object:nil];
    }
    if (!audience.window) {
        for (NSWindow *window in NSApp.windows) {
            if ([window.title isEqualToString:@"Symphos Output"] && ![window isKindOfClass:NSPanel.class]) {
                [audience bind:window];
                break;
            }
        }
    }
    return audience.window ? [audience update:fullscreen] : fullscreen;
}
