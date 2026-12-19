// Native interface capture. Each requested stereo pair uses one input-only AUHAL.
// The realtime callback writes into a preallocated buffer and the Rust SPSC ring.
#import <AudioToolbox/AudioToolbox.h>
#import <CoreAudio/CoreAudio.h>
#import <AVFoundation/AVFoundation.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>

typedef void (*DeviceCallback)(void *, const char *, const char *, uint32_t);
typedef void (*SampleCallback)(void *, const float *, const float *, uint32_t, uint32_t, uint32_t);

static AudioObjectPropertyAddress property(AudioObjectPropertySelector selector, AudioObjectPropertyScope scope) {
    return (AudioObjectPropertyAddress){selector, scope, kAudioObjectPropertyElementMain};
}

static uint32_t input_channels(AudioObjectID device) {
    AudioObjectPropertyAddress address = property(kAudioDevicePropertyStreamConfiguration, kAudioObjectPropertyScopeInput);
    UInt32 size = 0;
    if (AudioObjectGetPropertyDataSize(device, &address, 0, NULL, &size) || !size) return 0;
    AudioBufferList *list = malloc(size);
    if (!list) return 0;
    uint32_t count = 0;
    if (!AudioObjectGetPropertyData(device, &address, 0, NULL, &size, list)) {
        for (UInt32 i = 0; i < list->mNumberBuffers; ++i) count += list->mBuffers[i].mNumberChannels;
    }
    free(list);
    return count;
}

static CFStringRef device_string(AudioObjectID device, AudioObjectPropertySelector selector) {
    AudioObjectPropertyAddress address = property(selector, kAudioObjectPropertyScopeGlobal);
    CFStringRef value = NULL;
    UInt32 size = sizeof(value);
    if (AudioObjectGetPropertyData(device, &address, 0, NULL, &size, &value)) return NULL;
    return value;
}

void symphos_input_devices(DeviceCallback callback, void *context) {
    @autoreleasepool {
        AudioObjectPropertyAddress address = property(kAudioHardwarePropertyDevices, kAudioObjectPropertyScopeGlobal);
        UInt32 size = 0;
        if (AudioObjectGetPropertyDataSize(kAudioObjectSystemObject, &address, 0, NULL, &size) || !size) return;
        AudioObjectID *devices = malloc(size);
        if (!devices) return;
        if (!AudioObjectGetPropertyData(kAudioObjectSystemObject, &address, 0, NULL, &size, devices)) {
            for (UInt32 i = 0; i < size / sizeof(AudioObjectID); ++i) {
                AudioObjectID device = devices[i];
                uint32_t channels = input_channels(device);
                if (!channels) continue;
                CFStringRef uid = device_string(device, kAudioDevicePropertyDeviceUID);
                CFStringRef name = device_string(device, kAudioObjectPropertyName);
                char uid_text[1025], name_text[1025];
                if (uid && name && CFStringGetCString(uid, uid_text, sizeof(uid_text), kCFStringEncodingUTF8) &&
                    CFStringGetCString(name, name_text, sizeof(name_text), kCFStringEncodingUTF8) &&
                    strcmp(name_text, "Symphos capture") != 0) {
                    callback(context, uid_text, name_text, channels);
                }
                if (uid) CFRelease(uid);
                if (name) CFRelease(name);
            }
        }
        free(devices);
    }
}

typedef struct {
    AudioUnit unit;
    AudioObjectID device;
    SampleCallback callback;
    void *context;
    float *buffer;
    UInt32 capacity;
    double rate;
    bool initialized;
    bool started;
} InterfaceCapture;

static OSStatus input_callback(void *context, AudioUnitRenderActionFlags *flags,
                               const AudioTimeStamp *time, UInt32 bus, UInt32 frames,
                               AudioBufferList *unused) {
    (void)bus; (void)unused;
    InterfaceCapture *capture = context;
    if (frames > capture->capacity) return kAudioUnitErr_TooManyFramesToProcess;
    AudioBufferList list = {.mNumberBuffers = 1, .mBuffers = {{2, frames * 2 * sizeof(float), capture->buffer}}};
    OSStatus status = AudioUnitRender(capture->unit, flags, time, 1, frames, &list);
    if (status == noErr && list.mBuffers[0].mData && list.mBuffers[0].mDataByteSize >= frames * 2 * sizeof(float)) {
        const float *samples = list.mBuffers[0].mData;
        capture->callback(capture->context, samples, samples + 1, frames, 2, 2);
    }
    return status;
}

int32_t symphos_input_destroy(void *opaque) {
    InterfaceCapture *capture = opaque;
    if (!capture) return noErr;
    if (capture->started) {
        OSStatus status = AudioOutputUnitStop(capture->unit);
        if (status) return status;
        capture->started = false;
    }
    if (capture->initialized) {
        OSStatus status = AudioUnitUninitialize(capture->unit);
        if (status) return status;
        capture->initialized = false;
    }
    if (capture->unit) {
        OSStatus status = AudioComponentInstanceDispose(capture->unit);
        if (status) return status;
    }
    free(capture->buffer);
    free(capture);
    return noErr;
}

// Returns 1 while a microphone authorization request is pending, -1 if denied.
static int input_permission(void) {
    AVAuthorizationStatus status = [AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio];
    if (status == AVAuthorizationStatusAuthorized) return 0;
    if (status == AVAuthorizationStatusNotDetermined) {
        static atomic_bool requested = false;
        if (!atomic_exchange(&requested, true)) {
            [AVCaptureDevice requestAccessForMediaType:AVMediaTypeAudio completionHandler:^(BOOL granted) { (void)granted; }];
        }
        return 1;
    }
    return -1;
}

int32_t symphos_input_create(const char *uid, uint32_t left, uint32_t right, SampleCallback callback,
                            void *context, void **result, uint32_t *rate, char *error, uint32_t error_size) {
    @autoreleasepool {
        *result = NULL;
        int permission = input_permission();
        if (permission) {
            snprintf(error, error_size, "%s", permission > 0 ? "Waiting for microphone permission" : "Enable microphone access in System Settings → Privacy & Security → Microphone");
            return -1;
        }
        InterfaceCapture *capture = calloc(1, sizeof(*capture));
        if (!capture) return -1;
        *result = capture;
        capture->callback = callback;
        capture->context = context;
        CFStringRef device_uid = CFStringCreateWithCString(NULL, uid, kCFStringEncodingUTF8);
        AudioObjectPropertyAddress address = property(kAudioHardwarePropertyTranslateUIDToDevice, kAudioObjectPropertyScopeGlobal);
        UInt32 size = sizeof(capture->device);
        const char *step = "find audio interface";
        OSStatus status = AudioObjectGetPropertyData(kAudioObjectSystemObject, &address, sizeof(device_uid), &device_uid, &size, &capture->device);
        if (device_uid) CFRelease(device_uid);
        if (status || !capture->device) goto failed;
        uint32_t channels = input_channels(capture->device);
        if (left >= channels || right >= channels) { step = "select the requested input channels"; goto failed; }
        AudioComponentDescription description = {kAudioUnitType_Output, kAudioUnitSubType_HALOutput, kAudioUnitManufacturer_Apple, 0, 0};
        AudioComponent component = AudioComponentFindNext(NULL, &description);
        step = "create input audio unit";
        if (!component || (status = AudioComponentInstanceNew(component, &capture->unit))) goto failed;
        UInt32 on = 1, off = 0;
        step = "enable input";
        status = AudioUnitSetProperty(capture->unit, kAudioOutputUnitProperty_EnableIO, kAudioUnitScope_Input, 1, &on, sizeof(on));
        if (status) goto failed;
        step = "disable output";
        status = AudioUnitSetProperty(capture->unit, kAudioOutputUnitProperty_EnableIO, kAudioUnitScope_Output, 0, &off, sizeof(off));
        if (status) goto failed;
        step = "select interface";
        status = AudioUnitSetProperty(capture->unit, kAudioOutputUnitProperty_CurrentDevice, kAudioUnitScope_Global, 0, &capture->device, sizeof(capture->device));
        if (status) goto failed;
        AudioStreamBasicDescription device_format;
        size = sizeof(device_format);
        step = "read input format";
        status = AudioUnitGetProperty(capture->unit, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Input, 1, &device_format, &size);
        if (status || device_format.mSampleRate < 8000 || device_format.mSampleRate > 384000) goto failed;
        capture->rate = device_format.mSampleRate;
        *rate = (uint32_t)capture->rate;
        AudioStreamBasicDescription format = {capture->rate, kAudioFormatLinearPCM, kAudioFormatFlagsNativeFloatPacked,
                                              2 * sizeof(float), 1, 2 * sizeof(float), 2, 32, 0};
        step = "set stereo Float32 capture format";
        status = AudioUnitSetProperty(capture->unit, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Output, 1, &format, sizeof(format));
        if (status) goto failed;
        SInt32 map[2] = {(SInt32)left, (SInt32)right};
        step = "map interface channels";
        status = AudioUnitSetProperty(capture->unit, kAudioOutputUnitProperty_ChannelMap, kAudioUnitScope_Output, 1, map, sizeof(map));
        if (status) goto failed;
        UInt32 capacity = 8192;
        step = "set maximum callback size";
        status = AudioUnitSetProperty(capture->unit, kAudioUnitProperty_MaximumFramesPerSlice, kAudioUnitScope_Global, 0, &capacity, sizeof(capacity));
        if (status) goto failed;
        size = sizeof(capacity);
        status = AudioUnitGetProperty(capture->unit, kAudioUnitProperty_MaximumFramesPerSlice, kAudioUnitScope_Global, 0, &capacity, &size);
        if (status || !capacity || capacity > 65536) goto failed;
        capture->capacity = capacity;
        capture->buffer = calloc(capacity * 2, sizeof(float));
        if (!capture->buffer) goto failed;
        AURenderCallbackStruct proc = {input_callback, capture};
        step = "register input callback";
        status = AudioUnitSetProperty(capture->unit, kAudioOutputUnitProperty_SetInputCallback, kAudioUnitScope_Global, 0, &proc, sizeof(proc));
        if (status) goto failed;
        step = "initialize interface";
        status = AudioUnitInitialize(capture->unit);
        if (status) goto failed;
        capture->initialized = true;
        return noErr;
    failed:
        snprintf(error, error_size, "Could not %s (Core Audio status %d)", step, (int)status);
        return status ? status : -1;
    }
}

int32_t symphos_input_start(void *opaque) {
    InterfaceCapture *capture = opaque;
    OSStatus status = AudioOutputUnitStart(capture->unit);
    capture->started = status == noErr;
    return status;
}

bool symphos_input_changed(void *opaque) {
    InterfaceCapture *capture = opaque;
    AudioObjectPropertyAddress address = property(kAudioDevicePropertyNominalSampleRate, kAudioObjectPropertyScopeGlobal);
    Float64 rate = 0;
    UInt32 size = sizeof(rate);
    return AudioObjectGetPropertyData(capture->device, &address, 0, NULL, &size, &rate) != noErr || rate != capture->rate;
}
