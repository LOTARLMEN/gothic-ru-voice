#pragma once
#include <windows.h>
#include <cwchar>
#include <string>

// Single writer per field. Odd sequence marks a request being replaced.
// The worker only acknowledges a sequence after its last buffer finishes.
namespace Silero {
    struct Channel {
        volatile LONG seq, done, ready, failed;
        LONG voice, rate, volume, length;
        wchar_t text[262144];
    };
    static_assert(sizeof(Channel) == 524320);
    inline Channel* data = nullptr;
    inline HANDLE mapping = nullptr, child = nullptr;
    inline LONG pending = 0;

    inline bool Alive() {
        return child && WaitForSingleObject(child, 0) == WAIT_TIMEOUT;
    }

    inline void Publish(int voice, int rate, int volume, const wchar_t* text, size_t count) {
        InterlockedIncrement(&data->seq);
        data->voice = voice;
        data->rate = rate;
        data->volume = volume;
        data->length = (LONG)count;
        if (count) memcpy(data->text, text, count * sizeof(wchar_t));
        LONG seq = InterlockedIncrement(&data->seq);
        pending = count ? seq : 0;
    }

    inline void Shutdown() {
        if (data) {
            Publish(-2, 0, 0, nullptr, 0);
            UnmapViewOfFile(data);
            data = nullptr;
        }
        if (mapping) CloseHandle(mapping);
        if (child) CloseHandle(child);
        mapping = child = nullptr;
    }

    inline bool Start() {
        if (Alive()) return true;
        Shutdown();
        wchar_t path[MAX_PATH];
        DWORD length = GetModuleFileNameW(nullptr, path, MAX_PATH);
        if (!length || length >= MAX_PATH) return false;
        std::wstring dir(path);
        dir.resize(dir.find_last_of(L'\\') + 1);
        dir += L"NaturalReader\\runtime";
        std::wstring python = dir + L"\\python.exe";
#ifdef READER_BRIDGE_TEST
        if (GetEnvironmentVariableW(L"READER_TEST_DIR", path, MAX_PATH) > 0) {
            dir = path;
            python = dir + L"\\python.exe";
        }
#endif
        const wchar_t* root = dir.c_str();
        const wchar_t* exe = python.c_str();
        if (GetFileAttributesW(exe) == INVALID_FILE_ATTRIBUTES ||
            GetFileAttributesW((dir + L"\\reader_worker.py").c_str()) == INVALID_FILE_ATTRIBUTES ||
            GetFileAttributesW((dir + L"\\v5_ru.pt").c_str()) == INVALID_FILE_ATTRIBUTES) return false;
        wchar_t name[100], cmd[1024];
        DWORD pid = GetCurrentProcessId();
        swprintf_s(name, L"Local\\NaturalReader_%lu_%llu", pid, GetTickCount64());
        mapping = CreateFileMappingW(INVALID_HANDLE_VALUE, nullptr, PAGE_READWRITE, 0, sizeof(Channel), name);
        if (!mapping || GetLastError() == ERROR_ALREADY_EXISTS) { Shutdown(); return false; }
        data = (Channel*)MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, sizeof(Channel));
        if (!data) { Shutdown(); return false; }
        swprintf_s(cmd, L"\"%s\" -E -s -B -X utf8 reader_worker.py %s %lu", exe, name, pid);
        STARTUPINFOW startup = {};
        startup.cb = sizeof(startup);
        PROCESS_INFORMATION process = {};
        if (!CreateProcessW(exe, cmd, nullptr, nullptr, FALSE, CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS,
                            nullptr, root, &startup, &process)) { Shutdown(); return false; }
        CloseHandle(process.hThread);
        child = process.hProcess;
        return true;
    }

    inline bool Play(const wchar_t* text, int voice, int rate, int volume) {
        size_t n = wcslen(text);
        if (!n || n > 262144 || !Start() || data->ready < 0) return false;
        Publish(voice, rate, volume, text, n);
        return true;
    }
    inline void Stop() {
        if (pending) Publish(-1, 0, 0, nullptr, 0);
    }
    inline bool Playing() {
        return pending && Alive() && data->ready >= 0 && data->done != pending;
    }
}
