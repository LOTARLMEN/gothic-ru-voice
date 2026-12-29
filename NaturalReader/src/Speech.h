#pragma once

#include <sapi.h>
#include <string>
#include "Silero.h"
#pragma comment(lib, "sapi.lib")
#pragma comment(lib, "ole32.lib")

// Call only on the game thread. Release COM in Game_Exit, never in DllMain.
namespace ReaderSpeech {
    namespace Detail {
        inline ISpVoice* engine = nullptr;
        inline bool ownsCOM = false;
        inline int selected = -1;
        inline std::wstring retryText;
        inline int retryRate, retryVolume;

        inline bool Initialize() {
            if (engine) return true;
            HRESULT hr = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
            if (FAILED(hr) && hr != RPC_E_CHANGED_MODE) return false;
            ownsCOM = SUCCEEDED(hr);
            hr = CoCreateInstance(CLSID_SpVoice, nullptr, CLSCTX_INPROC_SERVER,
                                  IID_PPV_ARGS(&engine));
            if (SUCCEEDED(hr)) return true;
            if (ownsCOM) CoUninitialize();
            ownsCOM = false;
            return false;
        }

        // Restrict fallback to known local Russian voices in the x86 registry.
        inline bool Select(int index) {
            if (selected == index) return true;
            static const wchar_t* const paths[] = {
                L"HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Speech\\Voices\\Tokens\\TTS_MS_RU-RU_DMITRY_NATIVE",
                L"HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Speech\\Voices\\Tokens\\TTS_MS_RU-RU_ANDRIAN_NATIVE",
                L"HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Speech\\Voices\\Tokens\\TTS_MS_RU-RU_SVETLANA_NATIVE",
                L"HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Speech\\Voices\\Tokens\\TTS_MS_RU-RU_DARIYA_NATIVE",
                L"HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Speech\\Voices\\Tokens\\TTS_MS_RU-RU_IRINA_11.0"
            };
            ISpObjectToken* token = nullptr;
            HRESULT hr = CoCreateInstance(CLSID_SpObjectToken, nullptr, CLSCTX_INPROC_SERVER,
                                          IID_PPV_ARGS(&token));
            if (FAILED(hr)) return false;
            hr = token->SetId(nullptr, paths[index], FALSE);
            if (SUCCEEDED(hr)) hr = engine->SetVoice(token);
            token->Release();
            if (SUCCEEDED(hr)) selected = index;
            return SUCCEEDED(hr);
        }
    }

    inline bool IsPlaying() {
        if (Silero::pending) return Silero::Playing();
        return Detail::engine && Detail::engine->WaitUntilDone(0) == S_FALSE;
    }

    inline void Stop() {
        Detail::retryText.clear();
        Silero::Stop();
        if (Detail::engine)
            Detail::engine->Speak(nullptr, SPF_ASYNC | SPF_PURGEBEFORESPEAK, nullptr);
    }

    inline bool Play(const wchar_t* text, int voice, int rate, int volume) {
        if (volume <= 0 || volume > 100) return false;
        if (!text || !*text) return false;
        Stop();
        if (rate < -10) rate = -10;
        if (rate > 10) rate = 10;
        if ((voice == 4 || voice == 5) && Silero::Play(text, voice, rate, volume)) {
            Detail::retryText = text;
            Detail::retryRate = rate;
            Detail::retryVolume = volume;
            return true;
        }
        if (!Detail::Initialize()) return false;
        if (voice < 0 || voice > 3) voice = 0;
        for (int attempt = -1; attempt < 5; ++attempt) {
            if (attempt == voice) continue;
            if (!Detail::Select(attempt < 0 ? voice : attempt)) continue;
            if (FAILED(Detail::engine->SetRate(rate))) continue;
            if (FAILED(Detail::engine->SetVolume(static_cast<USHORT>(volume)))) continue;
            const DWORD flags = SPF_ASYNC | SPF_PURGEBEFORESPEAK | SPF_IS_NOT_XML;
            if (SUCCEEDED(Detail::engine->Speak(text, flags, nullptr))) return true;
        }
        return false;
    }

    // Called on the game thread. Never restart a cancelled document.
    inline bool Recover() {
        if (!Silero::pending || Detail::retryText.empty() || Silero::Playing()) return false;
        if (Silero::data->done == Silero::pending && Silero::data->failed != Silero::pending) {
            Detail::retryText.clear();
            return false;
        }
        std::wstring text;
        text.swap(Detail::retryText);
        Play(text.c_str(), 0, Detail::retryRate, Detail::retryVolume);
        return true;
    }

    inline void Shutdown() {
        Stop();
        Silero::Shutdown();
        if (Detail::engine) Detail::engine->Release();
        Detail::engine = nullptr;
        Detail::selected = -1;
        if (Detail::ownsCOM) CoUninitialize();
        Detail::ownsCOM = false;
    }
}
