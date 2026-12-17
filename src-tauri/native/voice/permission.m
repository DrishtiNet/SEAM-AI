#import <AVFoundation/AVFoundation.h>
#include <stdatomic.h>
#include <stdbool.h>

int seam_ptt_permission(void) {
    @autoreleasepool {
        @try {
            AVAuthorizationStatus status = [AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio];
            if (status == AVAuthorizationStatusAuthorized) {
                return 1;
            }
            if (status != AVAuthorizationStatusNotDetermined) {
                return -1;
            }
            static atomic_bool prompt_started = false;
            if (!atomic_exchange(&prompt_started, true)) {
                [AVCaptureDevice requestAccessForMediaType:AVMediaTypeAudio
                                       completionHandler:^(BOOL granted) {
                    (void)granted; // A later explicit press must recheck permission.
                }];
            }
            return 0;
        } @catch (NSException *ignored) {
            (void)ignored;
            return -1;
        }
    }
}
