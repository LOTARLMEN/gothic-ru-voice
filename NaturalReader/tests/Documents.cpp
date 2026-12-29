#include "../src/Documents.h"
#include "../src/Preview.h"
#include "../src/Background.h"
#include <cassert>
int main() {
    Background bg;
    assert(!bg.Close(false, true));
    assert(!bg.ConsumeStop(true));
    assert(!bg.Close(true, false));
    assert(bg.Close(true, true));
    assert(bg.ConsumeStop(true));
    assert(!bg.ConsumeStop(true));
    assert(bg.Close(true, true));
    assert(!bg.ConsumeStop(false));
    assert(!bg.Active());
    assert(bg.Close(true, true));
    bg.Clear();
    assert(!bg.ConsumeStop(true));
    Preview p;
    Narration n;
    int calls = 0, stops = 0;
    auto play = [&](const wchar_t* text, int voice, int rate, int volume) {
        assert(*text && voice == n.voice && rate == n.rate-10 && volume == n.volume*10);
        ++calls;
        return true;
    };
    auto stop = [&]() { ++stops; };
    // Replay the observed options without any intermediate menu frames.
    int sequence[] = {1,2,3,4,5,4,5,4};
    for (int value : sequence) {
        n.voice = value;
        assert(p.Change(n, false, play, stop));
    }
    n.rate = 11;
    assert(p.Change(n, false, play, stop));
    n.volume = 9;
    assert(p.Change(n, false, play, stop));
    n.volume = 10;
    assert(p.Change(n, false, play, stop));
    assert(calls == 11 && p.Leave() && !p.Leave());
    n.volume = 0;
    assert(!p.Change(n, false, play, stop));
    n.volume = 10;
    n.enabled = 0;
    assert(!p.Change(n, false, play, stop));
    n.enabled = 1;
    assert(!p.Change(n, true, play, stop));
    assert(stops == 3 && calls == 11 && !p.Active());
    Documents d;
    assert(d.Text(0).empty());
    d.Append(0, 0, " \t\r\n");
    assert(d.Text(0).empty());
    d.Append(0, 1, "end");
    d.Append(1, 0, "other");
    d.Append(0, 0, " title ");
    d.Append(0, 0, "first\nsecond");
    assert(d.Text(0) == "title\nfirst\nsecond\n\nend");
    assert(d.Text(1) == "other");
    d.Clear();
    d.Append(0, 0, "new");
    assert(d.Text(0) == "new" && d.Text(1).empty());
}
