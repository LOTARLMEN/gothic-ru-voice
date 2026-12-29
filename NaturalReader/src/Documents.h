#pragma once
#include <map>
#include <string>

class Documents {
    std::map<int, std::map<int, std::string>> pages;
public:
    void Append(int id, int page, const char* text) {
        if (!text) return;
        std::string line(text);
        auto start = line.find_first_not_of(" \t\r\n");
        if (start == std::string::npos) return;
        auto& out = pages[id][page];
        if (!out.empty()) out += '\n';
        out.append(line, start, line.find_last_not_of(" \t\r\n") - start + 1);
    }
    std::string Text(int id) const {
        std::string result;
        auto doc = pages.find(id);
        if (doc != pages.end()) {
            for (const auto& page : doc->second) {
                if (!result.empty()) result += "\n\n";
                result += page.second;
            }
        }
        return result;
    }
    void Clear() { pages.clear(); }
};
