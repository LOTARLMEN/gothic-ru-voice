#include "../src/Documents.h"
#include "../src/Preview.h"
#include "../src/Background.h"
#include "../src/Journal.h"
#include <cassert>
static void TestJournal() {
    std::string read;
    auto callback = [&](bool latest, const std::string& full, const std::string& newest) {
        read = latest ? newest : full;
        return true;
    };
    assert(!ReadJournalRow(callback, "Empty", "\n---\n  \t", true));
    const std::string row = " One\n---\nTwo\nlines\n---\nThree\n---\n";
    assert(ReadJournalRow(callback, "Title", row, true) && read == "Three");
    assert(ReadJournalRow(callback, "Title", row, false));
    assert(read == "Title\n\nOne\n\nTwo\nlines\n\nThree");
    assert(ReadJournalRow(callback, "", "\xC4\xED\xE5\xE2\xED\xE8\xEA", true));
    assert(read == "\xC4\xED\xE5\xE2\xED\xE8\xEA");

    Journal j;
    using Act = Journal::Action;
    assert(!j.RequestLatest());
    j.Add("first");
    j.Add("second");
    j.Add("  ");
    assert(!j.Pending() && j.RequestLatest());
    j.Add("third");
    assert(j.TakeRequested() == "second");
    j.StartedShortcut();
    assert(j.InGame() && j.Key(true, true) == Act::Stop);
    assert(j.RequestLatest() && j.TakeRequested() == "third");
    j.Started(false);
    assert(j.Key(true, true, true) == Act::Read);
    j.Configure(true, true, false);
    j.Add("fourth");
    assert(j.Pending() && j.RequestLatest() && !j.Pending());
    j.ResetWorld();
    assert(!j.Requested() && !j.RequestLatest());
    j.Configure(true, false, false);
    assert(j.enabled && !j.automatic && !j.background && j.voice == 5);
    j.Add("disabled");
    assert(!j.Pending() && j.Key(false, false) == Act::IgnoreKey);
    assert(j.Key(false, true) == Act::Read);
    j.Started(false);
    assert(j.Close(true) && !j.InGame());
    j.Configure(true, true, true);
    j.Started(false);
    assert(!j.Close(true) && j.InGame());
    assert(j.Key(true, true) == Act::Stop && !j.Reading());
    j.Add("One");
    j.Add("Two");
    assert(j.Next(0, false).empty() && j.Next(3000, false).empty());
    assert(j.Next(3001, true).empty() && j.Next(3700, true).empty());
    assert(j.Next(3701, true) == "One");
    j.Started(true);
    assert(j.InGame() && !j.Close(true));
    assert(j.Next(8000, false).empty());
    j.Forget();
    assert(j.Next(8001, true).empty());
    assert(j.Next(8701, true) == "Two" && !j.Pending());
    j.Add("Three");
    j.RemoveRead("Title\n\nThree");
    assert(!j.Pending());
    j.Add("Four");
    j.Clear();
    assert(!j.Pending());
    j.Started(true);
    assert(j.Configure(true, false, true));
    j.Configure(false, true, true);
    assert(j.Key(false, true) == Act::IgnoreKey);
}
int main() {
    TestJournal();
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
