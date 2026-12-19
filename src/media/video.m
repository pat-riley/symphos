// AVFoundation video reads are confined to a Rust decoder worker. Only the
// file chooser runs on the application main thread. No audio track is opened.
#import <AppKit/AppKit.h>
#import <AVFoundation/AVFoundation.h>
#import <CoreVideo/CoreVideo.h>
#import <ImageIO/ImageIO.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#include <math.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

static void videoError(char *error, size_t capacity, NSString *message) {
    if (capacity) snprintf(error, capacity, "%s", (message ?: @"Video decoding failed.").UTF8String);
}

@interface SymphosVideoDecoder : NSObject
@property(nonatomic, strong) AVURLAsset *asset;
@property(nonatomic, strong) AVAssetTrack *track;
@property(nonatomic, strong) AVAssetReader *reader;
@property(nonatomic, strong) AVAssetReaderTrackOutput *output;
@property(nonatomic) CGAffineTransform transform;
@property(nonatomic) CGRect extent;
@property(nonatomic) double duration;
@property(nonatomic) double frameInterval;
@property(nonatomic) double trackStart;
@property(nonatomic) double trackEnd;
@property(nonatomic) double previousRequest;
@property(nonatomic) double frameTime;
@property(nonatomic) size_t width;
@property(nonatomic) size_t height;
@property(nonatomic) BOOL hasFrame;
@property(nonatomic) BOOL reachedEnd;
@property(nonatomic) CGImageSourceRef gif;
@property(nonatomic) double *gifEnds;
@property(nonatomic) size_t gifCount;
@property(nonatomic) size_t gifIndex;
@end
@implementation SymphosVideoDecoder
- (void)dealloc {
    if (_gif) CFRelease(_gif);
    free(_gifEnds);
}
@end

char *symphos_media_choose(void) {
    @autoreleasepool {
        NSOpenPanel *panel = [NSOpenPanel openPanel];
        panel.title = @"Import Media";
        NSMutableArray<UTType *> *types = [@[UTTypeImage, UTTypeGIF, UTTypeMovie, UTTypeAudio] mutableCopy];
        for (NSString *extension in @[@"dds", @"tga", @"ktx", @"ktx2"]) {
            UTType *type = [UTType typeWithFilenameExtension:extension];
            if (type) [types addObject:type];
        }
        panel.allowedContentTypes = types;
        panel.canChooseDirectories = NO;
        panel.canChooseFiles = YES;
        panel.allowsMultipleSelection = NO;
        if ([panel runModal] != NSModalResponseOK || !panel.URL) return NULL;
        return strdup(panel.URL.path.fileSystemRepresentation);
    }
}

static SymphosVideoDecoder *openGif(NSURL *url, char *error, size_t capacity) {
    CGImageSourceRef source = CGImageSourceCreateWithURL((__bridge CFURLRef)url, (__bridge CFDictionaryRef)@{
        (NSString *)kCGImageSourceShouldCache:@NO
    });
    if (!source) {
        videoError(error, capacity, @"Cannot open GIF image source.");
        return nil;
    }
    SymphosVideoDecoder *decoder = [SymphosVideoDecoder new];
    decoder.gif = source;
    if (!CGImageSourceGetType(source) || !CFEqual(CGImageSourceGetType(source), (__bridge CFStringRef)UTTypeGIF.identifier)) {
        videoError(error, capacity, @"File is not a valid GIF animation.");
        return nil;
    }
    decoder.gifCount = CGImageSourceGetCount(source);
    if (!decoder.gifCount || decoder.gifCount > 10000) {
        videoError(error, capacity, @"GIF must contain between 1 and 10,000 frames.");
        return nil;
    }
    decoder.gifEnds = calloc(decoder.gifCount, sizeof(double));
    if (!decoder.gifEnds) {
        videoError(error, capacity, @"Could not allocate GIF timing table.");
        return nil;
    }
    for (size_t i = 0; i < decoder.gifCount; i++) {
        @autoreleasepool {
            NSDictionary *properties = CFBridgingRelease(CGImageSourceCopyPropertiesAtIndex(source, i, NULL));
            if (i == 0) {
                double width = [properties[(NSString *)kCGImagePropertyPixelWidth] doubleValue];
                double height = [properties[(NSString *)kCGImagePropertyPixelHeight] doubleValue];
                if (!(width > 0 && height > 0) || !isfinite(width) || !isfinite(height)
                    || width > 16384. || height > 16384. || width * height > 64. * 1024. * 1024.) {
                    videoError(error, capacity, @"GIF dimensions are invalid or too large to decode safely.");
                    return nil;
                }
                double scale = fmin(1., 4096. / fmax(width, height));
                decoder.width = (size_t)fmax(1., round(width * scale));
                decoder.height = (size_t)fmax(1., round(height * scale));
            }
            NSDictionary *gif = properties[(NSString *)kCGImagePropertyGIFDictionary];
            NSNumber *delay = gif[(NSString *)kCGImagePropertyGIFUnclampedDelayTime] ?: gif[(NSString *)kCGImagePropertyGIFDelayTime];
            double seconds = delay.doubleValue;
            // Use a conventional 100ms fallback for missing/zero frame delay.
            // Respect properly specified short delays at centisecond precision.
            decoder.duration += isfinite(seconds) && seconds > 0 ? fmax(.01, seconds) : .1;
            decoder.gifEnds[i] = decoder.duration;
        }
    }
    decoder.gifIndex = SIZE_MAX;
    return decoder;
}

void *symphos_video_open(const char *path, size_t *width, size_t *height,
                        double *duration, char *error, size_t capacity) {
    @autoreleasepool {
        @try {
            NSString *file = [[NSFileManager defaultManager] stringWithFileSystemRepresentation:path length:strlen(path)];
            NSURL *url = [NSURL fileURLWithPath:file];
            if ([url.pathExtension.lowercaseString isEqualToString:@"gif"]) {
                SymphosVideoDecoder *decoder = openGif(url, error, capacity);
                if (!decoder) return NULL;
                *width = decoder.width;
                *height = decoder.height;
                *duration = decoder.duration;
                return (__bridge_retained void *)decoder;
            }
            AVURLAsset *asset = [AVURLAsset URLAssetWithURL:url options:@{AVURLAssetPreferPreciseDurationAndTimingKey:@YES}];
            // Metadata reads may require disk I/O. This function is called on
            // the decoder worker, and the synchronous properties are required
            // only here. The playback render loop never enters AVFoundation.
            #pragma clang diagnostic push
            #pragma clang diagnostic ignored "-Wdeprecated-declarations"
            AVAssetTrack *track = [asset tracksWithMediaType:AVMediaTypeVideo].firstObject;
            #pragma clang diagnostic pop
            if (!track) {
                videoError(error, capacity, @"No readable video track in this file.");
                return NULL;
            }
            const double seconds = CMTimeGetSeconds(asset.duration);
            CGRect source = (CGRect){CGPointZero, track.naturalSize};
            CGAffineTransform transform = track.preferredTransform;
            CGRect extent = CGRectStandardize(CGRectApplyAffineTransform(source, transform));
            if (!isfinite(seconds) || seconds <= 0 || !isfinite(extent.size.width) || !isfinite(extent.size.height)
                || extent.size.width < 1 || extent.size.height < 1) {
                videoError(error, capacity, @"Unsupported video dimensions or duration.");
                return NULL;
            }
            const double scale = fmin(1., 4096. / fmax(extent.size.width, extent.size.height));
            SymphosVideoDecoder *decoder = [SymphosVideoDecoder new];
            decoder.asset = asset;
            decoder.track = track;
            decoder.transform = transform;
            decoder.extent = extent;
            decoder.duration = seconds;
            decoder.width = (size_t)fmax(1., round(extent.size.width * scale));
            decoder.height = (size_t)fmax(1., round(extent.size.height * scale));
            float fps = track.nominalFrameRate;
            decoder.frameInterval = isfinite(fps) && fps > 0 ? 1. / fps : 1. / 30.;
            CMTimeRange timeRange = track.timeRange;
            decoder.trackStart = fmax(0., CMTimeGetSeconds(timeRange.start));
            decoder.trackEnd = fmin(seconds, CMTimeGetSeconds(CMTimeRangeGetEnd(timeRange)));
            if (!isfinite(decoder.trackStart) || !isfinite(decoder.trackEnd) || decoder.trackEnd <= decoder.trackStart) {
                videoError(error, capacity, @"Video track has no readable time range.");
                return NULL;
            }
            decoder.previousRequest = -1.;
            *width = decoder.width;
            *height = decoder.height;
            *duration = seconds;
            return (__bridge_retained void *)decoder;
        } @catch (NSException *exception) {
            videoError(error, capacity, exception.reason);
            return NULL;
        }
    }
}

static BOOL seekVideo(SymphosVideoDecoder *decoder, double seconds, char *error, size_t capacity) {
    [decoder.reader cancelReading];
    decoder.reader = nil;
    decoder.output = nil;
    NSError *nativeError = nil;
    AVAssetReader *reader = [[AVAssetReader alloc] initWithAsset:decoder.asset error:&nativeError];
    if (!reader) {
        videoError(error, capacity, nativeError.localizedDescription);
        return NO;
    }
    // Start slightly before the requested presentation timestamp. A duration
    // close to the clip end still has a valid nearest preceding video frame.
    double start = fmax(decoder.trackStart, seconds - fmax(.12, decoder.frameInterval * 2.));
    CMTime timestamp = CMTimeMakeWithSeconds(start, 600000);
    CMTime end = CMTimeMakeWithSeconds(decoder.trackEnd, 600000);
    reader.timeRange = CMTimeRangeFromTimeToTime(timestamp, end);
    AVAssetReaderTrackOutput *output = [[AVAssetReaderTrackOutput alloc] initWithTrack:decoder.track outputSettings:@{
        (NSString *)kCVPixelBufferPixelFormatTypeKey:@(kCVPixelFormatType_32BGRA)
    }];
    output.alwaysCopiesSampleData = NO;
    if (![reader canAddOutput:output]) {
        videoError(error, capacity, @"Video compression format cannot be decoded by AVFoundation.");
        return NO;
    }
    [reader addOutput:output];
    if (![reader startReading]) {
        videoError(error, capacity, reader.error.localizedDescription);
        return NO;
    }
    decoder.reader = reader;
    decoder.output = output;
    decoder.hasFrame = NO;
    decoder.reachedEnd = NO;
    return YES;
}

// Convert a decoded BGRA image into the display's oriented RGBA pixels. The
// common landscape case uses tight row iteration. Phone/video rotation and
// dimension changes use the track's inverse affine transform.
static BOOL copyFrame(SymphosVideoDecoder *decoder, CVPixelBufferRef pixel, uint8_t *rgba) {
    if (!pixel || CVPixelBufferGetPixelFormatType(pixel) != kCVPixelFormatType_32BGRA
        || CVPixelBufferLockBaseAddress(pixel, kCVPixelBufferLock_ReadOnly) != kCVReturnSuccess) return NO;
    const uint8_t *bgra = CVPixelBufferGetBaseAddress(pixel);
    const size_t stride = CVPixelBufferGetBytesPerRow(pixel);
    const size_t width = CVPixelBufferGetWidth(pixel);
    const size_t height = CVPixelBufferGetHeight(pixel);
    const CGSize natural = decoder.track.naturalSize;
    if (!bgra || width == 0 || height == 0 || stride / 4 < width) {
        CVPixelBufferUnlockBaseAddress(pixel, kCVPixelBufferLock_ReadOnly);
        return NO;
    }
    if (CGAffineTransformIsIdentity(decoder.transform) && width == decoder.width && height == decoder.height) {
        for (size_t y = 0; y < height; y++) {
            const uint8_t *row = bgra + y * stride;
            uint8_t *dest = rgba + y * width * 4;
            for (size_t x = 0; x < width; x++, row += 4, dest += 4) {
                dest[0] = row[2]; dest[1] = row[1]; dest[2] = row[0]; dest[3] = row[3];
            }
        }
    } else {
        CGAffineTransform inverse = CGAffineTransformInvert(decoder.transform);
        const CGRect extent = decoder.extent;
        const double dx = extent.size.width / decoder.width;
        const double dy = extent.size.height / decoder.height;
        const double sx = width / natural.width, sy = height / natural.height;
        for (size_t y = 0; y < decoder.height; y++) {
            CGPoint p = CGPointApplyAffineTransform(CGPointMake(extent.origin.x + .5 * dx, extent.origin.y + (y + .5) * dy), inverse);
            uint8_t *dest = rgba + y * decoder.width * 4;
            for (size_t x = 0; x < decoder.width; x++, dest += 4) {
                size_t ix = (size_t)fmax(0., fmin((double)width - 1., floor(p.x * sx)));
                size_t iy = (size_t)fmax(0., fmin((double)height - 1., floor(p.y * sy)));
                const uint8_t *source = bgra + iy * stride + ix * 4;
                dest[0] = source[2]; dest[1] = source[1]; dest[2] = source[0]; dest[3] = source[3];
                p.x += inverse.a * dx;
                p.y += inverse.b * dx;
            }
        }
    }
    CVPixelBufferUnlockBaseAddress(pixel, kCVPixelBufferLock_ReadOnly);
    return YES;
}

static BOOL imagePixels(CGImageRef image, size_t width, size_t height, uint8_t *rgba, char *error, size_t capacity) {
    CGColorSpaceRef color = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef context = CGBitmapContextCreate(rgba, width, height, 8, width * 4,
        color, kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big);
    CGColorSpaceRelease(color);
    if (!context) {
        videoError(error, capacity, @"Cannot allocate image rendering context.");
        return NO;
    }
    CGContextSetBlendMode(context, kCGBlendModeCopy);
    CGContextDrawImage(context, CGRectMake(0, 0, width, height), image);
    CGContextRelease(context);
    // The Rust interface accepts straight RGBA. Undo CoreGraphics' alpha
    // premultiplication to avoid applying it again in the texture upload.
    for (size_t i = 0; i < width * height * 4; i += 4) {
        const unsigned alpha = rgba[i + 3];
        if (alpha > 0 && alpha < 255) {
            for (size_t channel = 0; channel < 3; channel++) {
                rgba[i + channel] = (uint8_t)MIN(255u, ((unsigned)rgba[i + channel] * 255u + alpha / 2u) / alpha);
            }
        }
    }
    return YES;
}

uint8_t *symphos_media_still(const char *path, size_t *width, size_t *height, char *error, size_t capacity) {
    @autoreleasepool {
        NSString *file = [[NSFileManager defaultManager] stringWithFileSystemRepresentation:path length:strlen(path)];
        NSURL *url = [NSURL fileURLWithPath:file];
        CGImageSourceRef source = CGImageSourceCreateWithURL((__bridge CFURLRef)url, (__bridge CFDictionaryRef)@{
            (NSString *)kCGImageSourceShouldCache:@NO
        });
        if (!source) {
            videoError(error, capacity, @"Cannot open image with ImageIO.");
            return NULL;
        }
        NSDictionary *properties = CFBridgingRelease(CGImageSourceCopyPropertiesAtIndex(source, 0, NULL));
        double w = [properties[(NSString *)kCGImagePropertyPixelWidth] doubleValue];
        double h = [properties[(NSString *)kCGImagePropertyPixelHeight] doubleValue];
        if (!(w > 0 && h > 0) || !isfinite(w) || !isfinite(h) || w > 16384. || h > 16384. || w * h > 64. * 1024. * 1024.) {
            CFRelease(source);
            videoError(error, capacity, @"Image dimensions are invalid or too large to decode safely.");
            return NULL;
        }
        CGImageRef image = CGImageSourceCreateThumbnailAtIndex(source, 0, (__bridge CFDictionaryRef)@{
            (NSString *)kCGImageSourceCreateThumbnailFromImageAlways:@YES,
            (NSString *)kCGImageSourceCreateThumbnailWithTransform:@YES,
            (NSString *)kCGImageSourceThumbnailMaxPixelSize:@4096,
            (NSString *)kCGImageSourceShouldCache:@NO
        });
        CFRelease(source);
        if (!image) {
            videoError(error, capacity, @"Cannot decode image with ImageIO.");
            return NULL;
        }
        size_t x = CGImageGetWidth(image), y = CGImageGetHeight(image);
        uint8_t *rgba = x && y && x <= 4096 && y <= 4096 ? calloc(x * y, 4) : NULL;
        if (!rgba || !imagePixels(image, x, y, rgba, error, capacity)) {
            CGImageRelease(image);
            free(rgba);
            videoError(error, capacity, @"Cannot allocate decoded image pixels.");
            return NULL;
        }
        CGImageRelease(image);
        *width = x;
        *height = y;
        return rgba;
    }
}

void symphos_media_pixels_free(uint8_t *pixels) { free(pixels); }

static int gifFrame(SymphosVideoDecoder *decoder, double position, uint8_t *rgba, char *error, size_t capacity) {
    // Find the frame containing the requested timestamp. Exact clip-end
    // requests stay on its final frame until the caller loops or seeks.
    size_t low = 0, high = decoder.gifCount - 1;
    while (low < high) {
        size_t mid = low + (high - low) / 2;
        if (position < decoder.gifEnds[mid]) high = mid;
        else low = mid + 1;
    }
    if (low == decoder.gifIndex) return 0;
    CGImageRef image = CGImageSourceCreateThumbnailAtIndex(decoder.gif, low, (__bridge CFDictionaryRef)@{
        (NSString *)kCGImageSourceCreateThumbnailFromImageAlways:@YES,
        (NSString *)kCGImageSourceThumbnailMaxPixelSize:@(MAX(decoder.width, decoder.height)),
        (NSString *)kCGImageSourceShouldCache:@NO
    });
    if (!image) {
        videoError(error, capacity, @"Cannot decode the GIF frame.");
        return -1;
    }
    BOOL copied = imagePixels(image, decoder.width, decoder.height, rgba, error, capacity);
    CGImageRelease(image);
    if (!copied) return -1;
    decoder.gifIndex = low;
    return 1;
}

// Returns 1 for changed pixels, 0 for the same displayed frame, -1 for a
// decoding error. The reader advances only to the requested timeline point.
int symphos_video_frame(void *handle, double position, uint8_t *rgba, size_t length,
                       char *error, size_t capacity) {
    @autoreleasepool {
        @try {
            SymphosVideoDecoder *decoder = (__bridge SymphosVideoDecoder *)handle;
            if (!isfinite(position) || length != decoder.width * decoder.height * 4) {
                videoError(error, capacity, @"Invalid video frame request.");
                return -1;
            }
            if (decoder.gif) return gifFrame(decoder, position, rgba, error, capacity);
            const double interval = decoder.frameInterval;
            double target = fmax(decoder.trackStart, fmin(position, decoder.trackEnd - fmin(.001, interval * .1)));
            if (!decoder.reader || target < decoder.previousRequest - interval * .75
                || (decoder.hasFrame && target < decoder.frameTime - interval * .5)
                || (decoder.hasFrame && target - decoder.frameTime > .65)) {
                if (!seekVideo(decoder, target, error, capacity)) return -1;
            }
            decoder.previousRequest = target;
            if (decoder.hasFrame && (target <= decoder.frameTime + interval * .5 || decoder.reachedEnd)) return 0;
            CMSampleBufferRef chosen = NULL;
            while (YES) {
                CMSampleBufferRef sample = [decoder.output copyNextSampleBuffer];
                if (!sample) {
                    decoder.reachedEnd = YES;
                    break;
                }
                if (chosen) CFRelease(chosen);
                chosen = sample;
                double timestamp = CMTimeGetSeconds(CMSampleBufferGetPresentationTimeStamp(sample));
                if (isfinite(timestamp) && timestamp >= target - interval * .5) break;
            }
            if (!chosen) {
                if (decoder.reader.status == AVAssetReaderStatusFailed || !decoder.hasFrame) {
                    videoError(error, capacity, decoder.reader.error.localizedDescription ?: @"No video frame could be decoded.");
                    return -1;
                }
                return 0;
            }
            double timestamp = CMTimeGetSeconds(CMSampleBufferGetPresentationTimeStamp(chosen));
            BOOL copied = copyFrame(decoder, CMSampleBufferGetImageBuffer(chosen), rgba);
            CFRelease(chosen);
            if (!copied || !isfinite(timestamp)) {
                videoError(error, capacity, @"Could not read decoded video pixels.");
                return -1;
            }
            decoder.frameTime = timestamp;
            decoder.hasFrame = YES;
            return 1;
        } @catch (NSException *exception) {
            videoError(error, capacity, exception.reason);
            return -1;
        }
    }
}

void symphos_video_close(void *handle) {
    @autoreleasepool {
        SymphosVideoDecoder *decoder = (__bridge_transfer SymphosVideoDecoder *)handle;
        [decoder.reader cancelReading];
    }
}
