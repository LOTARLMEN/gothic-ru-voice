import re
from pathlib import Path

def mark_stress(text):
    rules = {}
    root = Path(__file__).resolve().parent
    if (root / "python312._pth").is_file():
        root = root.parent
    for line in (root / "NaturalReader_Dictionary.ini").read_text(encoding="utf-8-sig").splitlines():
        if not line.strip() or line.lstrip().startswith(("#",";")): continue
        word, marked = map(str.strip, line.split("=",1))
        if marked.replace("+","") != word or marked.count("+") != 1:
            raise ValueError(line)
        rules[word.casefold()] = marked.index("+")
    def replace(match):
        word = match.group()
        i = rules.get(word.casefold())
        return word if i is None else word[:i]+"+"+word[i:]
    return re.sub(r"[\w+]+",replace,text)
