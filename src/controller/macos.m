#import <GameController/GameController.h>
#include <stdint.h>
#include <stdio.h>

// Called on the UI thread. IDs last for one connection and survive list reordering.
typedef struct {
    uint64_t id;
    char name[128];
    float axes[4];
    float buttons[18];
} SymphosPad;

size_t symphos_gamepads(SymphosPad *out, size_t capacity) {
    static NSMapTable<GCController *, NSNumber *> *ids;
    static uint64_t nextID = 1;
    if (!ids) ids = [NSMapTable weakToStrongObjectsMapTable];
    size_t count = 0;
    for (GCController *device in GCController.controllers) {
        GCExtendedGamepad *p = device.extendedGamepad;
        if (!p || count == capacity) continue;
        NSNumber *key = [ids objectForKey:device];
        if (!key) {
            key = @(nextID++);
            [ids setObject:key forKey:device];
        }
        SymphosPad *s = &out[count++];
        s->id = key.unsignedLongLongValue;
        snprintf(s->name, sizeof(s->name), "%s", (device.vendorName ?: @"Gamepad").UTF8String);
        s->axes[0] = p.leftThumbstick.xAxis.value;
        s->axes[1] = p.leftThumbstick.yAxis.value;
        s->axes[2] = p.rightThumbstick.xAxis.value;
        s->axes[3] = p.rightThumbstick.yAxis.value;
        GCControllerButtonInput *touch = nil;
        if ([p isKindOfClass:GCDualSenseGamepad.class]) touch = ((GCDualSenseGamepad *)p).touchpadButton;
        if ([p isKindOfClass:GCDualShockGamepad.class]) touch = ((GCDualShockGamepad *)p).touchpadButton;
        // Matches controller::Control order after the four stick axes.
        GCControllerButtonInput *buttons[] = {p.buttonA, p.buttonB, p.buttonX, p.buttonY,
            p.leftShoulder, p.rightShoulder, p.leftTrigger, p.rightTrigger,
            p.dpad.up, p.dpad.down, p.dpad.left, p.dpad.right,
            p.leftThumbstickButton, p.rightThumbstickButton, p.buttonOptions, p.buttonMenu, p.buttonHome, touch};
        for (size_t i = 0; i < sizeof(buttons)/sizeof(buttons[0]); ++i) s->buttons[i] = buttons[i].value;
    }
    return count;
}
