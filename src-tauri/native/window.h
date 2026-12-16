#pragma once

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// Private synchronous ABI, shared with src/platform/apple_windows.rs.
// C and C++ must not save the callback context or send it to an OS callback.
enum SeamStatus {
    SEAM_OK = 0,
    SEAM_DENIED = 1,
    SEAM_UNSUPPORTED = 2,
    SEAM_UNAVAILABLE = 3,
    SEAM_CANCELLED = 4,
    SEAM_FAILED = 5,
    SEAM_PROMPT = 6,
    // macOS-only stages. Never carry a source identifier across this ABI.
    SEAM_MAC_FOREGROUND = 10,
    SEAM_MAC_VISIBLE_WINDOW = 11,
    SEAM_MAC_WINDOW_CHANGED = 12,
    SEAM_MAC_LIST_TIMEOUT = 13,
    SEAM_MAC_NOT_LISTED = 14,
    SEAM_MAC_SIZE = 15,
    SEAM_MAC_FRAME_TIMEOUT = 16,
    SEAM_MAC_FRAME_MISSING = 17,
    SEAM_MAC_FRAME_FORMAT = 18,
    SEAM_MAC_FRAME_UNREADABLE = 19
};

typedef struct {
    uint64_t window;
    uint32_t owner;
    int32_t status;
} SeamWindow;

typedef struct {
    void *context;
    int32_t (*cancelled)(void *);
    // Called once, on the calling thread, while the read-only mapping is alive.
    int32_t (*pixels)(void *, const uint8_t *, size_t, size_t, size_t);
} SeamRequest;

SeamWindow seam_selected_window(void);
int32_t seam_capture_window(SeamWindow target, SeamRequest request);

static inline int seam_valid_size(size_t w, size_t h) {
    return w && h && w <= 16384 && h <= 16384 && w <= (4096u * 4096u) / h;
}

#ifdef __cplusplus
}
#endif
