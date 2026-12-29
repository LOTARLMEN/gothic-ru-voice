// Include inside Gothic_II_Addon after JournalAdded is declared.
static bool JournalWorldReady() {
    return ogame && player && !ogame->inScriptStartup && !ogame->inLoadSaveGame &&
           !ogame->inLevelChange && !ogame->load_screen && !ogame->save_screen;
}

HOOK journalAddHook AS_IF(&oCLogTopic::AddEntry, &oCLogTopic::ReaderAddEntry, Union.GetEngineVersion() == 4);
void __fastcall oCLogTopic::ReaderAddEntry(zSTRING const& text) {
    // Gothic II 2.6 appends after the last node, unless the entry already
    // exists. Unarchive restores old nodes separately and bypasses AddEntry.
    auto* tail = &m_lstEntries;
    while (tail->next) tail = tail->next;
    THISCALL(journalAddHook)(text);
    if (!tail->next || !tail->next->data || !JournalWorldReady()) return;

    auto& added = tail->next->data->m_strDescription;
    if (added.Length() > 0) JournalAdded(std::string(added.ToChar(), added.Length()));
}

static bool JournalCanSpeak() {
    if (!JournalWorldReady() || ogame->singleStep || zCMenu::GetActive() ||
        (gameMan && (gameMan->exitSession || gameMan->exitGame ||
                     (gameMan->videoPlayer && gameMan->videoPlayer->IsPlaying()))))
        return false;
    auto* world = ogame->GetWorld();
    if (!world || player->GetHomeWorld() != world || player->IsDead() ||
        player->inventory2.IsOpen() || player->GetTalkingWith() ||
        !oCInformationManager::GetInformationManager().HasFinished())
        return false;
    // GetEM(1) only inspects an existing event manager.
    auto* events = player->GetEM(1);
    return !(events && events->GetCutsceneMode()) &&
           !(world->csPlayer && world->csPlayer->GetPlayingGlobalCutscene()) &&
           !oCDocumentManager::GetDocumentManager().GetEnableHandleEvent();
}
