#include "Documents.h"
#include "Preview.h"
#include "Background.h"
#include "Journal.h"
#include "UnionAfx.h"
#include "Speech.h"

extern void* __cdecl __RTDynamicCast(void*, long, void*, void*, int);
extern "C" __declspec(dllexport) uint RTDynamicCast_MT = (uint)__RTDynamicCast;

namespace Gothic_II_Addon {
    static Documents documents;
    static std::wstring current;
    static bool enabled;
    static int voice, rate, volume;
    static Preview preview;
    static Background background;
    static bool allowBackground;
    static Journal journal;
    static bool inWorld = false;
    static bool journalEnabled;

    // Keep diagnostics beside Gothic2.exe. Never record the document itself.
    static void Log(const char* event, int value = 0) {
        wchar_t path[MAX_PATH];
        DWORD length = GetModuleFileNameW(nullptr, path, MAX_PATH);
        if (!length || length >= MAX_PATH) return;
        auto file = wcsrchr(path, L'\\');
        if (!file || wcscpy_s(file + 1, MAX_PATH - (file + 1 - path), L"NaturalReader.log")) return;
        FILE* out = _wfopen(path, L"a");
        if (!out) return;
        fprintf(out, "%lu %s %d\n", GetTickCount(), event, value);
        fclose(out);
    }

    static void Settings() {
        if (!zoptions) return;
        enabled = zoptions->ReadBool("NATURALREADER", "Enabled", true);
        voice = zoptions->ReadInt("NATURALREADER", "Voice", 4);
        int index = zoptions->ReadInt("NATURALREADER", "Rate", 10);
        rate = index >= 0 && index <= 20 ? index - 10 : 0;
        int level = zoptions->ReadInt("NATURALREADER", "Volume", 10);
        volume = level >= 0 && level <= 10 ? level * 10 : 100;
        allowBackground = zoptions->ReadBool("NATURALREADER", "Background", false);
        journalEnabled = zoptions->ReadBool("NATURALREADER", "JournalEnabled", true);
        journal.voice = zoptions->ReadInt("NATURALREADER", "JournalVoice", 5);
        if (journal.voice < 0 || journal.voice > 5) journal.voice = 5;
        bool stopJournal = journal.Configure(enabled && volume && journalEnabled,
            zoptions->ReadBool("NATURALREADER", "JournalAuto", false),
            zoptions->ReadBool("NATURALREADER", "JournalBackground", false));
        if (stopJournal || !enabled || !volume || (background.Active() && !allowBackground)) {
            background.Clear();
            ReaderSpeech::Stop();
        }
    }

    static Narration live;
    static zCMenu* previewMenu = nullptr;

    static void LeavePreview() {
        previewMenu = nullptr;
        if (preview.Leave()) {
            ReaderSpeech::Stop();
            Log("preview left menu");
        }
    }

    static std::wstring DecodeRussian(const std::string& bytes) {
        std::wstring result(bytes.size(), L'\0');
        if (!bytes.empty()) {
            int count = MultiByteToWideChar(1251, 0, bytes.data(), (int)bytes.size(),
                                            result.data(), (int)result.size());
            result.resize(count);
        }
        return result;
    }

    static bool SpeakJournal(const std::string& bytes, bool automatic) {
        auto text = DecodeRussian(bytes);
        if (text.empty()) return false;
        background.Clear();
        journal.Forget();
        if (!ReaderSpeech::Play(text.c_str(), journal.voice, rate, volume)) {
            Log("journal speech failed");
            return false;
        }
        journal.Started(automatic);
        Log(automatic ? "journal automatic, bytes" : "journal manual, bytes", (int)bytes.size());
        return true;
    }

    static bool JournalKey(bool latest, const std::string& fullText, const std::string& newestText) {
        Settings();
        const auto& text = latest ? newestText : fullText;
        auto action = journal.Key(ReaderSpeech::IsPlaying(), !text.empty(), latest);
        if (action == Journal::Action::IgnoreKey) return false;
        if (action == Journal::Action::Stop) {
            ReaderSpeech::Stop();
            Log("journal stop");
        } else {
            Log(latest ? "journal selected latest, bytes" : "journal selected full, bytes", (int)text.size());
            if (SpeakJournal(text, false)) journal.RemoveRead(text);
        }
        return true;
    }

    static void JournalClosed() {
        if (journal.Close(ReaderSpeech::IsPlaying())) ReaderSpeech::Stop();
    }

    static void JournalAdded(const std::string& entry) {
        if (!inWorld) return;
        Settings();
        journal.Add(entry);
        Log("journal received, bytes", (int)entry.size());
    }

    static bool JournalShift() {
        return (zinput && (zinput->KeyPressed(KEY_LSHIFT) || zinput->KeyPressed(KEY_RSHIFT))) ||
               (GetKeyState(VK_SHIFT) & 0x8000);
    }

    #include "JournalAuto.inl"
    #include "JournalMenu.inl"

    static bool shortcutHeld = false;
    static bool RequestJournalShortcut() {
        if (!inWorld || !current.empty() || zCMenu::GetActive() || readerJournal) return false;
        if (shortcutHeld) return true;
        Settings();
        if (!journal.RequestLatest()) {
            Log("journal shortcut unavailable");
            return false;
        }
        shortcutHeld = true;
        background.Clear();
        ReaderSpeech::Stop();
        Log("journal shortcut requested");
        return true;
    }

    static void GameLoop() {
        if (previewMenu && !zCMenu::GetActive()) LeavePreview();
        if (ReaderSpeech::Recover()) Log("Silero unavailable, tried SAPI");
        // A dialogue can consume R before oCGame gets its input event.
        if (!zinput || !zinput->KeyPressed(KEY_R)) shortcutHeld = false;
        else if (!shortcutHeld && inWorld && JournalShift() && JournalWorldReady() &&
                 !oCInformationManager::GetInformationManager().HasFinished())
            RequestJournalShortcut();
        if (journal.Requested()) {
            if (inWorld && current.empty() && !previewMenu && JournalCanSpeak()) {
                auto text = journal.TakeRequested();
                Log("journal shortcut latest, bytes", (int)text.size());
                if (SpeakJournal(text, false)) journal.StartedShortcut();
            }
            return;
        }
        if (!journal.Reading() && !journal.Pending()) return;
        bool playing = ReaderSpeech::IsPlaying();
        if (!playing && journal.Reading()) journal.Forget();
        if (journal.Pending()) {
            bool safe = inWorld && !playing && current.empty() && !previewMenu && JournalCanSpeak();
            auto next = journal.Next(GetTickCount(), safe);
            if (!next.empty()) SpeakJournal(next, true);
        }
    }

    HOOK leaveHook AS_IF(&zCMenu::Leave, &zCMenu::ReaderLeave, Union.GetEngineVersion() == 4);
    void zCMenu::ReaderLeave() {
        if (this == previewMenu) LeavePreview();
        THISCALL(leaveHook)();
    }
    HOOK toggleHook AS_IF(&zCMenuItemChoice::ToggleValue, &zCMenuItemChoice::ReaderToggle, Union.GetEngineVersion() == 4);
    int zCMenuItemChoice::ReaderToggle(int direction, int wrap) {
        const int before = option;
        const int result = THISCALL(toggleHook)(direction, wrap);
        if (!direction || before == option || !m_parOnChgSetOptionSection.Length() ||
            _stricmp(m_parOnChgSetOptionSection.ToChar(), "NATURALREADER")) return result;
        auto menu = zCMenu::GetActive();
        auto key = m_parOnChgSetOption.ToChar();
        if (!menu || !key) return result;
        int* field = nullptr;
        bool journalMenu = !_stricmp(key, "JournalVoice") || !_stricmp(key, "JournalEnabled");
        if (!_stricmp(key, "Voice") || !_stricmp(key, "JournalVoice")) field = &live.voice;
        else if (!_stricmp(key, "Rate")) field = &live.rate;
        else if (!_stricmp(key, "Volume")) field = &live.volume;
        else if (!_stricmp(key, "Enabled") || !_stricmp(key, "JournalEnabled")) field = &live.enabled;
        if (!field) return result;

        if (previewMenu != menu) {
            LeavePreview();
            Settings();
            previewMenu = menu;
            live = {enabled, voice, rate + 10, volume / 10};
            if (journalMenu) live = {enabled && journalEnabled, journal.voice, rate + 10, volume / 10};
        }
        *field = journalMenu && field == &live.enabled ? (enabled && option) : option;
        Log(key, option);
        background.Clear();
        journal.Forget();
        bool played = preview.Change(live, field == &live.enabled, ReaderSpeech::Play, ReaderSpeech::Stop);
        if (played) Log(Silero::pending ? "preview Silero" : "preview SAPI", live.voice);
        else Log(live.enabled && live.volume && field != &live.enabled ?
                 "preview failed" : "preview muted or disabled", live.voice);
        return result;
    }
    static void InitReader() {
        Settings();
        if (enabled) Log("Silero launched", Silero::Start());
        Log("0.4.2 initialized, enabled", enabled);
    }

    static void ResetReader() {
        background.Clear();
        previewMenu = nullptr; preview.Leave();
        ReaderSpeech::Stop();
        current.clear();
        documents.Clear();
    }

    static void BeginLoad() {
        inWorld = false;
        shortcutHeld = false;
        journal.ResetWorld();
        ResetReader();
    }

    static void EndLoad() {
        Settings();
        inWorld = true;
    }

    static void ExitReader() {
        BeginLoad();
        ReaderSpeech::Shutdown();
    }

    HOOK lineHook AS_IF(&oCDocumentManager::PrintLine, &oCDocumentManager::ReaderLine, Union.GetEngineVersion() == 4);
    void __fastcall oCDocumentManager::ReaderLine(int id, int page, zSTRING& text) {
        documents.Append(id, page, text.ToChar());
        THISCALL(lineHook)(id, page, text);
    }

    HOOK linesHook AS_IF(&oCDocumentManager::PrintLines, &oCDocumentManager::ReaderLines, Union.GetEngineVersion() == 4);
    void __fastcall oCDocumentManager::ReaderLines(int id, int page, zSTRING& text) {
        documents.Append(id, page, text.ToChar());
        THISCALL(linesHook)(id, page, text);
    }

    HOOK showHook AS_IF(&oCDocumentManager::Show, &oCDocumentManager::ReaderShow, Union.GetEngineVersion() == 4);
    void __fastcall oCDocumentManager::ReaderShow(int id) {
        journal.Forget();
        background.Clear();
        ReaderSpeech::Stop();
        current.clear();
        THISCALL(showHook)(id);
        if (!GetEnableHandleEvent()) { ResetReader(); return; }
        auto bytes = documents.Text(id);
        Log("document bytes", (int)bytes.size());
        if (bytes.empty()) return;
        current = DecodeRussian(bytes);
    }

    HOOK eventHook AS_IF(&oCDocumentManager::HandleEvent, &oCDocumentManager::ReaderEvent, Union.GetEngineVersion() == 4);
    int oCDocumentManager::ReaderEvent(int key) {
        if (key == KEY_R && !current.empty() && GetEnableHandleEvent()) {
            Settings();
            if (enabled && volume) {
                if (ReaderSpeech::IsPlaying()) {
                    ReaderSpeech::Stop();
                    Log("stop");
                } else if (ReaderSpeech::Play(current.c_str(), voice, rate, volume)) {
                    if (Silero::pending) Log("queued Silero voice", voice);
                    else Log("started SAPI voice", ReaderSpeech::Detail::selected);
                } else Log("speech failed");
                return 1;
            }
        }
        int result = THISCALL(eventHook)(key);
        if (!GetEnableHandleEvent()) {
            if (background.Close(allowBackground && !current.empty(), ReaderSpeech::IsPlaying())) {
                documents.Clear();
                current.clear();
                Log("background started");
            } else ResetReader();
        }
        return result;
    }

    HOOK gameEventHook AS_IF(&oCGame::HandleEvent, &oCGame::ReaderGameEvent, Union.GetEngineVersion() == 4);
    int oCGame::ReaderGameEvent(int key) {
        if (key == KEY_R && JournalShift() && RequestJournalShortcut()) return 1;
        if (key == KEY_R && journal.Requested()) {
            journal.Clear();
            return 1;
        }
        if (key == KEY_R && journal.InGame() && ReaderSpeech::IsPlaying()) {
            journal.Clear();
            ReaderSpeech::Stop();
            Log("journal background stopped by R");
            return 1;
        }
        if (key == KEY_R && background.Active() && background.ConsumeStop(ReaderSpeech::IsPlaying())) {
            ReaderSpeech::Stop();
            Log("background stopped by R");
            return 1;
        }
        return THISCALL(gameEventHook)(key);
    }

    static CApplication* readerApp = Union.GetEngineVersion() != 4 ? nullptr :
        CApplication::CreateRefApplication(
            nullptr, InitReader, ExitReader,
            nullptr, GameLoop, nullptr, nullptr,
            nullptr, nullptr,
            BeginLoad, EndLoad, BeginLoad, EndLoad,
            BeginLoad, EndLoad, BeginLoad, EndLoad,
            nullptr, nullptr, nullptr, Settings);
}
