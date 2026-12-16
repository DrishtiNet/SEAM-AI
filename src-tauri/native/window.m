// macOS 14+, arm64 and x86_64. Screen Recording only; no AX or input monitoring.
#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>
#import <CoreMedia/CoreMedia.h>
#import <CoreVideo/CoreVideo.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <dispatch/dispatch.h>
#import <math.h>
#import <unistd.h>
#import "window.h"

static SeamWindow currentWindow(void) {
    pid_t pid = NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier;
    if (pid <= 0 || pid == getpid()) return (SeamWindow){0, 0, SEAM_MAC_FOREGROUND};
    if (!CGPreflightScreenCaptureAccess()) return (SeamWindow){0, 0, SEAM_PROMPT};

    // Front to back. The top normal window must belong to the foreground app.
    // Do not pick another window if this one is unavailable or protected.
    NSArray *windows = CFBridgingRelease(CGWindowListCopyWindowInfo(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID));
    for (NSDictionary *entry in windows) {
        if ([entry[(__bridge NSString *)kCGWindowLayer] integerValue] != 0) continue;
        if ([entry[(__bridge NSString *)kCGWindowOwnerPID] intValue] != pid) break;
        NSNumber *sharing = entry[(__bridge NSString *)kCGWindowSharingState];
        if (sharing && sharing.integerValue == kCGWindowSharingNone)
            return (SeamWindow){0, 0, SEAM_DENIED};
        CGWindowID window = [entry[(__bridge NSString *)kCGWindowNumber] unsignedIntValue];
        if (window == kCGNullWindowID) break;
        return (SeamWindow){window, (uint32_t)pid, SEAM_OK};
    }
    return (SeamWindow){0, 0, SEAM_MAC_VISIBLE_WINDOW};
}

SeamWindow seam_selected_window(void) {
    @autoreleasepool {
        @try { return currentWindow(); }
        @catch (NSException *exception) { return (SeamWindow){0, 0, SEAM_FAILED}; }
    }
}

static int32_t validate(SeamWindow target, SeamRequest request) {
    if (request.cancelled(request.context)) return SEAM_CANCELLED;
    SeamWindow current = currentWindow();
    if (current.status == SEAM_PROMPT) return SEAM_DENIED;
    if (current.status == SEAM_MAC_FOREGROUND || current.status == SEAM_MAC_VISIBLE_WINDOW)
        return SEAM_MAC_WINDOW_CHANGED;
    if (current.status != SEAM_OK) return current.status;
    if (current.window != target.window || current.owner != target.owner) return SEAM_MAC_WINDOW_CHANGED;
    return SEAM_OK;
}

// No callback captures the Rust context. On cancellation or timeout a late
// completion only releases its ARC-owned values; it can never publish pixels.
static int32_t waitFor(dispatch_semaphore_t ready, SeamRequest request, NSTimeInterval deadline,
                       int32_t timeoutStatus) {
    for (;;) {
        if (request.cancelled(request.context)) return SEAM_CANCELLED;
        if (NSProcessInfo.processInfo.systemUptime >= deadline) return timeoutStatus;
        if (!dispatch_semaphore_wait(ready, dispatch_time(DISPATCH_TIME_NOW, 8 * NSEC_PER_MSEC)))
            return SEAM_OK;
    }
}

static int32_t failure(NSError *error, int32_t captureStatus) {
    if (!CGPreflightScreenCaptureAccess() ||
        error.code == SCStreamErrorUserDeclined)
        return SEAM_DENIED;
    return captureStatus;
}

static int32_t capture(SeamWindow target, SeamRequest request) {
    if (request.cancelled(request.context)) return SEAM_CANCELLED;
    if (target.status == SEAM_PROMPT) {
        // No window was bound at trigger time. Even a grant requires a fresh
        // press after refocusing the intended app. Never capture the dialog.
        static dispatch_once_t prompt;
        dispatch_once(&prompt, ^{ CGRequestScreenCaptureAccess(); });
        return SEAM_DENIED;
    }
    if (target.status != SEAM_OK) return target.status;
    NSTimeInterval deadline = NSProcessInfo.processInfo.systemUptime + 2.5;
    int32_t result = validate(target, request);
    if (result) return result;

    dispatch_semaphore_t listed = dispatch_semaphore_create(0);
    __block SCWindow *selected = nil;
    __block NSError *lookupError = nil;
    [SCShareableContent getShareableContentExcludingDesktopWindows:YES
                                             onScreenWindowsOnly:YES
                                               completionHandler:^(SCShareableContent *content, NSError *error) {
        lookupError = error;
        for (SCWindow *window in content.windows) {
            if (window.windowID == target.window && window.windowLayer == 0 &&
                window.owningApplication.processID == (pid_t)target.owner && window.isOnScreen) {
                selected = window;
                break;
            }
        }
        dispatch_semaphore_signal(listed);
    }];
    result = waitFor(listed, request, deadline, SEAM_MAC_LIST_TIMEOUT);
    if (result) return result;
    if (!selected || lookupError) return failure(lookupError, SEAM_MAC_NOT_LISTED);

    SCContentFilter *filter = [[SCContentFilter alloc] initWithDesktopIndependentWindow:selected];
    double scale = filter.pointPixelScale;
    double width = round(CGRectGetWidth(filter.contentRect) * scale);
    double height = round(CGRectGetHeight(filter.contentRect) * scale);
    if (!(width >= 1 && width <= 16384 && height >= 1 && height <= 16384) ||
        !seam_valid_size((size_t)width, (size_t)height)) return SEAM_MAC_SIZE;

    SCStreamConfiguration *config = [[SCStreamConfiguration alloc] init];
    config.width = (size_t)width;
    config.height = (size_t)height;
    config.ignoreShadowsSingleWindow = YES;
    config.pixelFormat = kCVPixelFormatType_32BGRA;
    config.showsCursor = NO;
    config.capturesAudio = NO;
    result = validate(target, request);
    if (result) return result;

    dispatch_semaphore_t completed = dispatch_semaphore_create(0);
    __block id retainedPixelBuffer = nil;
    __block NSError *captureError = nil;
    [SCScreenshotManager captureSampleBufferWithFilter:filter
                                        configuration:config
                                    completionHandler:^(CMSampleBufferRef sample, NSError *error) {
        captureError = error;
        if (!error && sample && CMSampleBufferDataIsReady(sample)) {
            CVPixelBufferRef image = CMSampleBufferGetImageBuffer(sample);
            if (image) retainedPixelBuffer = (__bridge id)image;
        }
        dispatch_semaphore_signal(completed);
    }];
    result = waitFor(completed, request, deadline, SEAM_MAC_FRAME_TIMEOUT);
    if (result) return result;
    if (captureError || !retainedPixelBuffer) return failure(captureError, SEAM_MAC_FRAME_MISSING);
    result = validate(target, request);
    if (result) return result;
    __attribute__((objc_precise_lifetime)) id held = retainedPixelBuffer;
    CVPixelBufferRef buffer = (__bridge CVPixelBufferRef)held;
    if (CVPixelBufferGetPixelFormatType(buffer) != kCVPixelFormatType_32BGRA ||
        CVPixelBufferGetWidth(buffer) != config.width ||
        CVPixelBufferGetHeight(buffer) != config.height)
        return SEAM_MAC_FRAME_FORMAT;
    if (CVPixelBufferLockBaseAddress(buffer, kCVPixelBufferLock_ReadOnly) != kCVReturnSuccess)
        return SEAM_MAC_FRAME_UNREADABLE;
    @try {
        result = request.pixels(request.context, CVPixelBufferGetBaseAddress(buffer),
                                config.width, config.height, CVPixelBufferGetBytesPerRow(buffer));
    } @finally {
        CVPixelBufferUnlockBaseAddress(buffer, kCVPixelBufferLock_ReadOnly);
    }
    return result == SEAM_UNAVAILABLE ? SEAM_MAC_FRAME_UNREADABLE : result;
}

int32_t seam_capture_window(SeamWindow target, SeamRequest request) {
    @autoreleasepool {
        @try { return capture(target, request); }
        @catch (NSException *exception) { return SEAM_FAILED; }
    }
}
