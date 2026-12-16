// Synthetic checks for the shared ABI; no capture or desktop dependency.
#include "window.h"

#include <assert.h>
#ifdef __cplusplus
#define ASSERT static_assert
#else
#define ASSERT _Static_assert
#endif
ASSERT(sizeof(SeamWindow)==16,"window struct");
ASSERT(offsetof(SeamWindow, owner)==8,"owner");
ASSERT(offsetof(SeamWindow, status)==12,"status");
ASSERT(sizeof(SeamRequest)==3*sizeof(void *),"request struct");
ASSERT(SEAM_OK==0 && SEAM_DENIED==1 && SEAM_UNSUPPORTED==2 &&
       SEAM_UNAVAILABLE==3 && SEAM_CANCELLED==4 && SEAM_FAILED==5 && SEAM_PROMPT==6,
       "status protocol mismatch");
ASSERT(SEAM_MAC_FOREGROUND==10 &&
       SEAM_MAC_VISIBLE_WINDOW==11 &&
       SEAM_MAC_WINDOW_CHANGED==12 &&
       SEAM_MAC_LIST_TIMEOUT==13 &&
       SEAM_MAC_NOT_LISTED==14 &&
       SEAM_MAC_SIZE==15 &&
       SEAM_MAC_FRAME_TIMEOUT==16 &&
       SEAM_MAC_FRAME_MISSING==17 &&
       SEAM_MAC_FRAME_FORMAT==18 &&
       SEAM_MAC_FRAME_UNREADABLE==19,
       "macOS diagnostic status protocol mismatch");
int main(void) {
    assert(seam_valid_size(1, 1));
    assert(seam_valid_size(4096, 4096));
    assert(seam_valid_size(5120, 2160));
    assert(seam_valid_size(16384, 1024));
    assert(!seam_valid_size(16385, 1));
    assert(!seam_valid_size(4096, 4097));
    assert(!seam_valid_size(4097, 4096));
    assert(!seam_valid_size(0, 100));
    assert(!seam_valid_size(100, 0));
    assert(!seam_valid_size(SIZE_MAX, SIZE_MAX));
    return 0;
}
