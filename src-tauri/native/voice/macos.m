#import "voice.h"
#import <AppKit/AppKit.h>
#import <CoreFoundation/CoreFoundation.h>
#import <CoreAudio/CoreAudio.h>

// Deliberately use classic system-bundle voices. The modern AVFoundation voice
// catalog is not an installed-asset attestation and must not be a fallback.
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"

static BOOL has_local_output(void) {
    AudioObjectPropertyAddress property = {
        kAudioHardwarePropertyDefaultOutputDevice,
        kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyElementMain
    };
    AudioDeviceID device = kAudioObjectUnknown;
    UInt32 size = sizeof(device);
    return AudioObjectGetPropertyData(kAudioObjectSystemObject, &property, 0, NULL, &size, &device) == noErr
        && device != kAudioObjectUnknown;
}

void *seam_voice_open(void) {
    @autoreleasepool {
        @try {
            if (!has_local_output()) {
                return NULL;
            }
            NSArray<NSString *> *available = [NSSpeechSynthesizer availableVoices];
            NSArray<NSArray<NSString *> *> *allow = @[
                @[@"com.apple.speech.synthesis.voice.Fred", @"/System/Library/Speech/Voices/Fred.SpeechVoice"],
                @[@"com.apple.speech.synthesis.voice.Alex", @"/System/Library/Speech/Voices/Alex.SpeechVoice"]
            ];
            for (NSArray<NSString *> *entry in allow) {
                NSString *identifier = entry[0];
                BOOL directory = NO;
                if (![available containsObject:identifier] ||
                    ![[NSFileManager defaultManager] fileExistsAtPath:entry[1] isDirectory:&directory] ||
                    !directory) {
                    continue;
                }
                NSSpeechSynthesizer *synth = [[NSSpeechSynthesizer alloc] initWithVoice:identifier];
                if (synth && [synth.voice isEqualToString:identifier]) {
                    return (__bridge_retained void *)synth;
                }
            }
            return NULL;
        } @catch (NSException *failure) {
            (void)failure;
            return NULL;
        }
    }
}

int seam_voice_speak(void *handle, const char *text) {
    @autoreleasepool {
        @try {
            NSSpeechSynthesizer *synth = (__bridge NSSpeechSynthesizer *)handle;
            NSString *fixed = [NSString stringWithUTF8String:text];
            if (!has_local_output() || !fixed.length || fixed.length > 180) {
                return -1;
            }
            return [synth startSpeakingString:fixed] ? 0 : -1;
        } @catch (NSException *failure) {
            (void)failure;
            return -1;
        }
    }
}

int seam_voice_stop(void *handle) {
    @autoreleasepool {
        @try {
            NSSpeechSynthesizer *synth = (__bridge NSSpeechSynthesizer *)handle;
            [synth stopSpeakingAtBoundary:NSSpeechImmediateBoundary];
            return 0;
        } @catch (NSException *failure) {
            (void)failure;
            return -1;
        }
    }
}

int seam_voice_active(void *handle) {
    @autoreleasepool {
        @try {
            // Service the owner's run loop briefly; never wait for an utterance.
            CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.001, true);
            NSSpeechSynthesizer *synth = (__bridge NSSpeechSynthesizer *)handle;
            return synth.isSpeaking;
        } @catch (NSException *failure) {
            (void)failure;
            return -1;
        }
    }
}

void seam_voice_close(void *handle) {
    @autoreleasepool {
        @try {
            seam_voice_stop(handle);
            NSSpeechSynthesizer *synth = (__bridge_transfer NSSpeechSynthesizer *)handle;
            (void)synth;
        } @catch (NSException *failure) {
            (void)failure;
        }
    }
}

#pragma clang diagnostic pop
