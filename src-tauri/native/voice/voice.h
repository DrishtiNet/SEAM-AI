#pragma once
#ifdef __cplusplus
extern "C" {
#endif
void *seam_voice_open(void);
int seam_voice_speak(void *handle, const char *text);
int seam_voice_stop(void *handle);
/* 1 = active, 0 = idle, -1 = failure. All calls are on the owning worker. */
int seam_voice_active(void *handle);
void seam_voice_close(void *handle);
#ifdef __cplusplus
}
#endif
