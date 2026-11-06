#import <IOKit/pwr_mgt/IOPMLib.h>
#include <stdint.h>

// Process-owned assertions: macOS also releases these if the process exits.
int32_t symphos_power_acquire(uint32_t *system, uint32_t *display) {
    IOReturn result = IOPMAssertionCreateWithName(kIOPMAssertionTypePreventUserIdleSystemSleep,
        kIOPMAssertionLevelOn, CFSTR("Symphos visualizer playback"), system);
    if (result != kIOReturnSuccess) return (int32_t)result;
    result = IOPMAssertionCreateWithName(kIOPMAssertionTypePreventUserIdleDisplaySleep,
        kIOPMAssertionLevelOn, CFSTR("Symphos visualizer playback"), display);
    if (result != kIOReturnSuccess) IOPMAssertionRelease(*system);
    return (int32_t)result;
}
void symphos_power_release(uint32_t system, uint32_t display) {
    IOPMAssertionRelease(display);
    IOPMAssertionRelease(system);
}
