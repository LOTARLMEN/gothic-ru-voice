// Include after JournalKey and JournalClosed inside Gothic_II_Addon.
static oCMenu_Log* readerJournal = nullptr;

HOOK journalInitHook AS_IF(&oCMenu_Log::ScreenInit, &oCMenu_Log::ReaderJournalInit, Union.GetEngineVersion() == 4);
void oCMenu_Log::ReaderJournalInit() {
    THISCALL(journalInitHook)();
    readerJournal = this;
}

HOOK journalDoneHook AS_IF(&oCMenu_Log::ScreenDone, &oCMenu_Log::ReaderJournalDone, Union.GetEngineVersion() == 4);
void oCMenu_Log::ReaderJournalDone() {
    if (readerJournal == this) {
        readerJournal = nullptr;
        JournalClosed();
    }
    THISCALL(journalDoneHook)();
}

// zCMenuItemList and zCMenuItemText consume events inside their own Run
// loops. Their HandleEvent functions receive the zCInputCallback subobject,
// not the start of zCView. Only dereference pointers supplied by the menu.
static bool JournalInput(int key, const void* callback) {
    auto menu = readerJournal;
    if (key != KEY_R || !menu || zCMenu::GetActive() != menu) return false;
    const int active = menu->m_mainSel;
    auto activeItem = active >= 0 && active < menu->m_listItems.GetNumInList()
        ? menu->m_listItems[active] : nullptr;
    const bool viewer = menu->contentViewer &&
        callback == static_cast<zCInputCallback*>(menu->contentViewer);
    zCMenuItemList* lists[] = {
        menu->listItemAct, menu->listItemOld, menu->listItemFailed, menu->listItemLog
    };
    for (auto list : lists) {
        if (!list) continue;
        const bool selected = viewer ? list->active != 0
            : callback == menu ? activeItem == list
            : callback == static_cast<zCInputCallback*>(list);
        if (!selected) continue;
        const int index = list->m_cur_element;
        if (index < 0 || index >= list->m_list.GetNumInList()) return false;
        const auto& row = list->m_list[index];
        if (row.content.Length() <= 0) return false;
        const bool latest = zinput && (zinput->KeyPressed(KEY_LSHIFT) || zinput->KeyPressed(KEY_RSHIFT));
        return ReadJournalRow(JournalKey, row.title.Length() ? row.title.ToChar() : "", row.content.ToChar(), latest);
    }
    return false;
}

HOOK journalEventHook AS_IF(&oCMenu_Log::HandleEvent, &oCMenu_Log::ReaderJournalEvent, Union.GetEngineVersion() == 4);
int oCMenu_Log::ReaderJournalEvent(int key) {
    if (JournalInput(key, this)) return 1;
    return THISCALL(journalEventHook)(key);
}

HOOK journalListHook AS_IF(&zCMenuItemList::HandleEvent, &zCMenuItemList::ReaderListEvent, Union.GetEngineVersion() == 4);
int zCMenuItemList::ReaderListEvent(int key) {
    if (JournalInput(key, this)) return 1;
    return THISCALL(journalListHook)(key);
}

HOOK journalTextHook AS_IF(&zCMenuItemText::HandleEvent, &zCMenuItemText::ReaderTextEvent, Union.GetEngineVersion() == 4);
int zCMenuItemText::ReaderTextEvent(int key) {
    if (JournalInput(key, this)) return 1;
    return THISCALL(journalTextHook)(key);
}
