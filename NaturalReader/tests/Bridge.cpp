#include <cassert>
#include <cstdio>
#include <initializer_list>
#include "../src/Silero.h"
#include "../src/Background.h"
#include "../src/Preview.h"

int main() {
    DWORD start = GetTickCount();
    assert(Silero::Start());
    HANDLE process = OpenProcess(SYNCHRONIZE, FALSE, GetProcessId(Silero::child));
    assert(process);
    while (!Silero::data->ready && Silero::Alive() && GetTickCount()-start < 60000) Sleep(50);
    printf("ready %ld, %lu ms\n", Silero::data->ready, GetTickCount()-start);
    assert(Silero::data->ready == 1);
    Background bg;
    // Run the real waveOut path with silent PCM.
    assert(Silero::Play(L"На закате мы вернулись в порт Архолоса. Незнакомец уже ждал нас.",4,0,0));
    assert(bg.Close(true, Silero::Playing()));
    Sleep(1100);
    assert(bg.ConsumeStop(Silero::Playing()));
    Silero::Stop();
    assert(!Silero::Playing());
    Sleep(120);
    for (int voice : {4,5}) {
        DWORD t = GetTickCount();
        Preview preview;
        Narration choice{1,voice,11,9};
        assert(preview.Change(choice, false, [](const wchar_t* text, int v, int rate, int volume) {
            assert(rate == 1 && volume == 90);
            return Silero::Play(text,v,rate,0);
        },Silero::Stop));
        LONG id = Silero::pending;
        while (Silero::Playing() && GetTickCount()-t < 15000) Sleep(25);
        printf("voice %d, %lu ms, done %ld, failed %ld\n", voice, GetTickCount()-t, Silero::data->done, Silero::data->failed);
        assert(Silero::data->failed != id && Silero::data->done == id && GetTickCount()-t > 600);
    }
    Silero::Shutdown();
    assert(WaitForSingleObject(process, 10000) == WAIT_OBJECT_0);
    CloseHandle(process);
}
