#pragma once

class Background {
    bool active = false;
public:
    bool Active() const { return active; }
    bool Close(bool allowed, bool playing) {
        return active = allowed && playing;
    }
    void Clear() { active = false; }
    bool ConsumeStop(bool playing) {
        bool consume = active && playing;
        Clear();
        return consume;
    }
};
