#import <AVFoundation/AVFoundation.h>
#import <AppKit/AppKit.h>

#include <string.h>

@interface SymphosRecorder : NSObject
@property AVAssetWriter *writer;
@property AVAssetWriterInput *video;
@property AVAssetWriterInput *audio;
@property AVAssetWriterInputPixelBufferAdaptor *pixels;
@property int width;
@property int height;
@property int rate;
@property int fps;
@property double lastVideoTime;
@property CVPixelBufferRef lastPixel;
@end
@implementation SymphosRecorder
- (void)dealloc {
    if (_lastPixel) CVPixelBufferRelease(_lastPixel);
}
@end
static void report(char *error, size_t size, NSString *message) {
    if (error && size) snprintf(error, size, "%s", (message ?: @"Recording failed").UTF8String);
}
static NSString *const RecordingFolder = @"SymphosRecordingFolder";
char *symphos_record_folder(int choose) {
    @autoreleasepool {
        NSUserDefaults *prefs = NSUserDefaults.standardUserDefaults;
        NSString *folder = [prefs stringForKey:RecordingFolder] ?:
            NSSearchPathForDirectoriesInDomains(NSMoviesDirectory, NSUserDomainMask, YES).firstObject;
        if (choose) {
            NSOpenPanel *panel = [NSOpenPanel openPanel];
            panel.title = @"Choose Recording Folder";
            panel.prompt = @"Choose Folder";
            panel.canChooseFiles = NO;
            panel.canChooseDirectories = YES;
            panel.canCreateDirectories = YES;
            panel.allowsMultipleSelection = NO;
            if (folder) panel.directoryURL = [NSURL fileURLWithPath:folder isDirectory:YES];
            if ([panel runModal] != NSModalResponseOK || !panel.URL) return NULL;
            folder = panel.URL.path;
            [prefs setObject:folder forKey:RecordingFolder];
        }
        return folder ? strdup(folder.UTF8String) : NULL;
    }
}
char *symphos_record_name(void) {
    @autoreleasepool {
        NSDateFormatter *formatter = [NSDateFormatter new];
        formatter.locale = [NSLocale localeWithLocaleIdentifier:@"en_US_POSIX"];
        formatter.dateFormat = @"yyyy-MM-dd HH.mm.ss";
        NSString *stamp = [formatter stringFromDate:NSDate.date];
        return strdup([@"Symphos " stringByAppendingString:stamp].UTF8String);
    }
}
void *symphos_record_open(const char *path, int width, int height, int fps, int rate, int hevc, uint64_t bitrate, char *error, size_t size) {
    @autoreleasepool {
        SymphosRecorder *r = [SymphosRecorder new];
        NSError *failure = nil;
        NSURL *url = [NSURL fileURLWithPath:[NSString stringWithUTF8String:path]];
        AVFileType type = [url.pathExtension.lowercaseString isEqualToString:@"mp4"] ? AVFileTypeMPEG4 : AVFileTypeQuickTimeMovie;
        r.writer = [[AVAssetWriter alloc] initWithURL:url fileType:type error:&failure];
        r.writer.shouldOptimizeForNetworkUse = YES;
        if (!r.writer) { report(error,size,failure.localizedDescription); return NULL; }
        r.width = width; r.height = height; r.rate = rate; r.fps = fps;
        NSMutableDictionary *compression = [@{AVVideoAverageBitRateKey:@(bitrate),AVVideoExpectedSourceFrameRateKey:@(fps),AVVideoMaxKeyFrameIntervalKey:@(fps*2),AVVideoAllowFrameReorderingKey:@NO} mutableCopy];
        if (!hevc) compression[AVVideoProfileLevelKey]=AVVideoProfileLevelH264HighAutoLevel;
        NSDictionary *video = @{AVVideoCodecKey:hevc ? AVVideoCodecTypeHEVC : AVVideoCodecTypeH264,
            AVVideoWidthKey:@(width), AVVideoHeightKey:@(height),
            AVVideoCompressionPropertiesKey:compression,
            AVVideoColorPropertiesKey:@{AVVideoColorPrimariesKey:AVVideoColorPrimaries_ITU_R_709_2,AVVideoTransferFunctionKey:AVVideoTransferFunction_ITU_R_709_2,AVVideoYCbCrMatrixKey:AVVideoYCbCrMatrix_ITU_R_709_2}};
        NSDictionary *audio = @{AVFormatIDKey:@(kAudioFormatMPEG4AAC),AVSampleRateKey:@(rate),AVNumberOfChannelsKey:@2,AVEncoderBitRateKey:@256000};
        if (![r.writer canApplyOutputSettings:video forMediaType:AVMediaTypeVideo] ||
            ![r.writer canApplyOutputSettings:audio forMediaType:AVMediaTypeAudio]) {
            report(error,size,@"Encoder cannot support this video size, frame rate, or audio format");
            return NULL;
        }
        r.video = [AVAssetWriterInput assetWriterInputWithMediaType:AVMediaTypeVideo outputSettings:video];
        r.video.expectsMediaDataInRealTime = YES;
        r.pixels = [AVAssetWriterInputPixelBufferAdaptor assetWriterInputPixelBufferAdaptorWithAssetWriterInput:r.video sourcePixelBufferAttributes:@{(NSString *)kCVPixelBufferPixelFormatTypeKey:@(kCVPixelFormatType_32BGRA), (NSString *)kCVPixelBufferWidthKey:@(width), (NSString *)kCVPixelBufferHeightKey:@(height)}];
        r.audio = [AVAssetWriterInput assetWriterInputWithMediaType:AVMediaTypeAudio outputSettings:audio];
        r.audio.expectsMediaDataInRealTime = YES;
        if (![r.writer canAddInput:r.video] || ![r.writer canAddInput:r.audio]) { report(error,size,@"Encoder cannot support this output configuration"); return NULL; }
        [r.writer addInput:r.video]; [r.writer addInput:r.audio];
        if (![r.writer startWriting]) { report(error,size,r.writer.error.localizedDescription); return NULL; }
        [r.writer startSessionAtSourceTime:kCMTimeZero];
        return (__bridge_retained void *)r;
    }
}
int symphos_record_video(void *handle, const uint8_t *bytes, size_t sourceStride, double seconds, char *error, size_t size) {
    @autoreleasepool {
        SymphosRecorder *r = (__bridge SymphosRecorder *)handle;
        if (r.writer.status == AVAssetWriterStatusFailed) { report(error,size,r.writer.error.localizedDescription); return -1; }
        if (!r.video.readyForMoreMediaData) return 0;
        CVPixelBufferRef pixel = NULL;
        CVReturn result = CVPixelBufferPoolCreatePixelBuffer(NULL, r.pixels.pixelBufferPool, &pixel);
        if (result != kCVReturnSuccess) { report(error,size,@"Could not allocate encoder frame"); return -1; }
        if (CVPixelBufferLockBaseAddress(pixel, 0) != kCVReturnSuccess) {
            CVPixelBufferRelease(pixel);
            report(error,size,@"Could not lock encoder frame");
            return -1;
        }
        uint8_t *dest = CVPixelBufferGetBaseAddress(pixel);
        size_t stride = CVPixelBufferGetBytesPerRow(pixel);
        if (stride == sourceStride) {
            memcpy(dest, bytes, stride * r.height);
        } else {
            for (int y=0; y<r.height; ++y) memcpy(dest+y*stride, bytes+y*sourceStride, (size_t)r.width*4);
        }
        CVPixelBufferUnlockBaseAddress(pixel,0);
        BOOL ok = [r.pixels appendPixelBuffer:pixel withPresentationTime:CMTimeMakeWithSeconds(seconds,600000)];
        if (ok) {
            // Retain only the most recent completed buffer. A heavily loaded
            // renderer may miss its final deadline while audio remains live.
            if (r.lastPixel) CVPixelBufferRelease(r.lastPixel);
            r.lastPixel = CVPixelBufferRetain(pixel);
            r.lastVideoTime = seconds;
        }
        CVPixelBufferRelease(pixel);
        if (!ok) { report(error,size,r.writer.error.localizedDescription); return -1; }
        return 1;
    }
}
int symphos_record_audio(void *handle, const float *samples, int frames, double seconds, char *error, size_t size) {
    @autoreleasepool {
        SymphosRecorder *r = (__bridge SymphosRecorder *)handle;
        if (r.writer.status == AVAssetWriterStatusFailed) { report(error,size,r.writer.error.localizedDescription); return -1; }
        if (!r.audio.readyForMoreMediaData) return 0;
        AudioStreamBasicDescription asbd = {0};
        asbd.mSampleRate=r.rate; asbd.mFormatID=kAudioFormatLinearPCM;
        asbd.mFormatFlags=kAudioFormatFlagIsFloat|kAudioFormatFlagIsPacked;
        asbd.mBytesPerPacket=8; asbd.mFramesPerPacket=1; asbd.mBytesPerFrame=8; asbd.mChannelsPerFrame=2; asbd.mBitsPerChannel=32;
        CMAudioFormatDescriptionRef format = NULL;
        CMBlockBufferRef block = NULL;
        CMSampleBufferRef sample = NULL;
        OSStatus status = CMAudioFormatDescriptionCreate(NULL,&asbd,0,NULL,0,NULL,NULL,&format);
        size_t length=(size_t)frames*8;
        if (!status) status=CMBlockBufferCreateWithMemoryBlock(NULL,NULL,length,NULL,NULL,0,length,0,&block);
        if (!status) status=CMBlockBufferReplaceDataBytes(samples,block,0,length);
        CMSampleTimingInfo timing = {CMTimeMake(1,r.rate),CMTimeMakeWithSeconds(seconds,600000),kCMTimeInvalid};
        if (!status) status=CMSampleBufferCreateReady(NULL,block,format,frames,1,&timing,0,NULL,&sample);
        BOOL ok = !status && [r.audio appendSampleBuffer:sample];
        if (sample) CFRelease(sample); if (block) CFRelease(block); if (format) CFRelease(format);
        if (!ok) { report(error,size,r.writer.error.localizedDescription ?: @"Could not encode audio buffer"); return -1; }
        return 1;
    }
}
int symphos_record_finish(void *handle, double seconds, char *error, size_t size) {
    @autoreleasepool {
        SymphosRecorder *r = (__bridge_transfer SymphosRecorder *)handle;
        // Give the final displayed image a duration spanning any late frame
        // deadlines. Preserve the captured audio clock without a black tail.
        if (r.lastPixel && seconds - r.lastVideoTime > 2.0 / r.fps) {
            double endFrame = seconds - 1.0 / r.fps;
            for (int attempt = 0; attempt < 500 && !r.video.readyForMoreMediaData; attempt++) {
                if (r.writer.status == AVAssetWriterStatusFailed) break;
                [NSThread sleepForTimeInterval:0.001];
            }
            if (!r.video.readyForMoreMediaData ||
                ![r.pixels appendPixelBuffer:r.lastPixel withPresentationTime:CMTimeMakeWithSeconds(endFrame,600000)]) {
                report(error,size,r.writer.error.localizedDescription ?: @"Could not extend the final video image");
                [r.writer cancelWriting];
                return 0;
            }
        }
        [r.writer endSessionAtSourceTime:CMTimeMakeWithSeconds(seconds,600000)];
        [r.video markAsFinished]; [r.audio markAsFinished];
        dispatch_semaphore_t done=dispatch_semaphore_create(0);
        [r.writer finishWritingWithCompletionHandler:^{ dispatch_semaphore_signal(done); }];
        if (dispatch_semaphore_wait(done,dispatch_time(DISPATCH_TIME_NOW,30*NSEC_PER_SEC)) != 0) {
            [r.writer cancelWriting];
            report(error,size,@"Video encoder timed out while finalizing the movie");
            return 0;
        }
        if (r.writer.status != AVAssetWriterStatusCompleted) { report(error,size,r.writer.error.localizedDescription); return 0; }
        return 1;
    }
}
void symphos_record_cancel(void *handle) {
    @autoreleasepool {
        SymphosRecorder *r = (__bridge_transfer SymphosRecorder *)handle;
        [r.writer cancelWriting];
    }
}
