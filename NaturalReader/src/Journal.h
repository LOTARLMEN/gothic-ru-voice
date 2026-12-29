#pragma once
#include <deque>
#include <string>

class Journal {
public:
    enum class Mode { Silent, Manual, Background, Automatic };
    enum class Action { IgnoreKey, Stop, Read };
    bool enabled = true, automatic = false, background = false;
    int voice = 5;

    bool Reading() const { return mode != Mode::Silent; }
    bool InGame() const { return mode == Mode::Background || mode == Mode::Automatic; }
    bool Pending() const { return !entries.empty(); }
    void Forget() { mode = Mode::Silent; waiting = false; }
    void Clear() { Forget(); entries.clear(); }

    // Only the active journal utterance may be affected by journal settings.
    bool Configure(bool on, bool autoRead, bool inBackground) {
        enabled = on;
        automatic = autoRead;
        background = inBackground;
        if (!enabled || !automatic) entries.clear();
        bool stop = Reading() && (!enabled || (mode == Mode::Automatic && !automatic) ||
                                 (mode == Mode::Background && !background));
        if (stop) Forget();
        return stop;
    }

    Action Key(bool playing, bool hasText) {
        if (!enabled) return Action::IgnoreKey;
        if (Reading() && playing) {
            Clear();
            return Action::Stop;
        }
        Forget();
        return hasText ? Action::Read : Action::IgnoreKey;
    }
    void Started(bool autoRead) {
        mode = autoRead ? Mode::Automatic : Mode::Manual;
    }
    bool Close(bool playing) {
        if (mode != Mode::Manual) return false;
        mode = playing && background ? Mode::Background : Mode::Silent;
        return playing && !background;
    }
    void Add(const std::string& entry) {
        if (!enabled || !automatic || entry.find_first_not_of(" \t\r\n") == std::string::npos) return;
        entries.push_back(entry);
        waiting = false;
    }
    void RemoveRead(const std::string& text) {
        for (auto it = entries.begin(); it != entries.end();) {
            if (text.find(*it) != std::string::npos) it = entries.erase(it);
            else ++it;
        }
    }
    std::string Next(unsigned now, bool safe) {
        if (!safe || entries.empty()) {
            waiting = false;
            return {};
        }
        if (!waiting) {
            waiting = true;
            since = now;
            return {};
        }
        if (now - since < 700) return {};
        waiting = false;
        auto text = std::move(entries.front());
        entries.pop_front();
        return text;
    }
private:
    Mode mode = Mode::Silent;
    std::deque<std::string> entries;
    bool waiting = false;
    unsigned since = 0;
};

// The engine builds each row in chronological order, separating log entries
// with LF --- LF. Read the selected row directly, even for duplicate titles.
template<class Callback>
inline bool ReadJournalRow(Callback callback, const std::string& title, const std::string& content, bool latest) {
    std::string history, newest;
    constexpr char separator[] = "\n---\n";
    size_t pos = 0;
    while (pos < content.size()) {
        const auto end = content.find(separator, pos);
        const auto first = content.find_first_not_of(" \r\n\t", pos);
        if (first != std::string::npos && first < end) {
            const auto last = content.find_last_not_of(" \r\n\t", end == std::string::npos ? end : end - 1);
            newest.assign(content, first, last - first + 1);
            if (!history.empty()) history += "\n\n";
            history += newest;
        }
        if (end == std::string::npos) break;
        pos = end + sizeof(separator) - 1;
    }
    if (history.empty()) return false;
    if (!title.empty()) history = title + "\n\n" + history;
    return callback(latest, history, newest);
}
