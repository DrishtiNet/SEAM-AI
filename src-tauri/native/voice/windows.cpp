#include "voice.h"
#include <windows.h>
#include <sapi.h>
#include <wrl/client.h>
#include <new>

using Microsoft::WRL::ComPtr;

struct Voice {
    ComPtr<ISpVoice> engine;
    ~Voice() {
        engine.Reset();
        CoUninitialize();
    }
};

void *seam_voice_open(void) {
    if (FAILED(CoInitializeEx(nullptr, COINIT_MULTITHREADED))) {
        return nullptr;
    }
    auto *voice = new (std::nothrow) Voice;
    if (!voice) {
        CoUninitialize();
        return nullptr;
    }
    if (FAILED(CoCreateInstance(CLSID_SpVoice, nullptr, CLSCTX_INPROC_SERVER,
                                IID_PPV_ARGS(voice->engine.GetAddressOf())))) {
        delete voice;
        return nullptr;
    }
    // Restrict to these installed Microsoft desktop SAPI tokens. Do not
    // enumerate or select defaults, third-party, or OneCore/online tokens.
    constexpr const wchar_t *tokens[] = {
        L"HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Speech\\Voices\\Tokens\\MSTTS_V110_enUS_DavidM",
        L"HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Speech\\Voices\\Tokens\\MSTTS_V110_enUS_ZiraM",
    };
    for (auto id : tokens) {
        ComPtr<ISpObjectToken> token;
        if (SUCCEEDED(CoCreateInstance(CLSID_SpObjectToken, nullptr, CLSCTX_INPROC_SERVER,
                                       IID_PPV_ARGS(token.GetAddressOf()))) &&
            SUCCEEDED(token->SetId(nullptr, id, FALSE)) &&
            SUCCEEDED(voice->engine->SetVoice(token.Get())) &&
            SUCCEEDED(voice->engine->SetOutput(nullptr, TRUE))) {
            return voice;
        }
    }
    delete voice;
    return nullptr;
}

int seam_voice_speak(void *handle, const char *text) {
    wchar_t bounded[181]{};
    // Rust only calls this with an ASCII fixed template, at most 180 characters.
    const int size = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, text, -1,
                                        bounded, ARRAYSIZE(bounded));
    if (size <= 1) {
        return -1;
    }
    return SUCCEEDED(static_cast<Voice *>(handle)->engine->Speak(
        bounded, SPF_ASYNC | SPF_PURGEBEFORESPEAK | SPF_IS_NOT_XML, nullptr)) ? 0 : -1;
}

int seam_voice_stop(void *handle) {
    return SUCCEEDED(static_cast<Voice *>(handle)->engine->Speak(
        nullptr, SPF_ASYNC | SPF_PURGEBEFORESPEAK, nullptr)) ? 0 : -1;
}

int seam_voice_active(void *handle) {
    SPVOICESTATUS status{};
    if (FAILED(static_cast<Voice *>(handle)->engine->GetStatus(&status, nullptr))) {
        return -1;
    }
    return status.dwRunningState == SPRS_DONE ? 0 : 1;
}

void seam_voice_close(void *handle) {
    seam_voice_stop(handle);
    delete static_cast<Voice *>(handle);
}
