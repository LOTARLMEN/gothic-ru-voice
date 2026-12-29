#pragma once

struct Narration {
    int enabled = 1, voice = 0, rate = 10, volume = 10;
};

class Preview {
    bool active = false;
public:
    bool Active() const { return active; }
    bool Leave() {
        const bool stop = active;
        active = false;
        return stop;
    }

    // Called directly from ToggleValue. No later menu frame is required.
    template<class Play, class Stop>
    bool Change(const Narration& n, bool enabledSwitch, Play play, Stop stop) {
        active = false;
        if (enabledSwitch || !n.enabled || !n.volume) {
            stop();
            return false;
        }
        active = play(L"На закате мы вернулись в порт Архолоса.",
                      n.voice, n.rate - 10, n.volume * 10);
        return active;
    }
};
