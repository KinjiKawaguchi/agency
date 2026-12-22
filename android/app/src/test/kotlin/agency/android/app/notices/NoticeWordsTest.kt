package agency.android.app.notices

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test

/** The words are the iPhone's (`PUSH_AGENT_REPLIED` and the rest), and a notice has no field for the words of a reply. */
class NoticeWordsTest {
    private val ja = NoticeWords.forLanguage("ja")
    private val en = NoticeWords.forLanguage("en")
    private fun reply(label: String?) = Notice.Reply("t", label, NoticeTarget.Conversation("acme", "app", "coder"))
    private fun request(team: String?, title: String?) = Notice.Request("t", team, title, NoticeTarget.Request("acme", "app", "r-1"))

    @Test fun aReplyNamesTheAgentOrNoAgent() {
        assertEquals("エージェント「Coder」が返信しました", ja.title(reply("Coder")))
        assertEquals("エージェントが返信しました", ja.title(reply(null)))
        assertEquals("AI agent “Coder” replied", en.title(reply("Coder")))
        assertEquals("An AI agent replied", en.title(reply(null)))
    }

    @Test fun aDeviceNamesItselfOrNothing() {
        assertEquals("ブラウザやアプリ「Pixel」が追加を待っています", ja.title(Notice.Device("t", "Pixel")))
        assertEquals("ブラウザやアプリが追加を待っています", ja.title(Notice.Device("t", null)))
        assertEquals("Device “Pixel” is waiting to be added", en.title(Notice.Device("t", "Pixel")))
        assertEquals("A device is waiting to be added", en.title(Notice.Device("t", null)))
    }

    @Test fun aHeldChangeNamesItsOrgOrNothingAndNeverWhatItChanges() {
        assertEquals("Acme の変更が、組織の鍵の署名を待っています", ja.title(Notice.HeldChange("t", "Acme")))
        assertEquals("変更が、組織の鍵の署名を待っています", ja.title(Notice.HeldChange("t", null)))
        assertEquals("A change to Acme waits for the root key’s signature", en.title(Notice.HeldChange("t", "Acme")))
        assertEquals("A change waits for the root key’s signature", en.title(Notice.HeldChange("t", null)))
        assertNull(en.body(Notice.HeldChange("t", "Acme")))
    }

    @Test fun aRequestSaysItsTeamAndTitleOnlyWhenTheNodeLetsThemOut() {
        assertEquals("あなたを待っているリクエストがあります", ja.title(request("App", "Ship it")))
        assertEquals("App: 「Ship it」", ja.body(request("App", "Ship it")))
        assertEquals("App: “Ship it”", en.body(request("App", "Ship it")))
        assertNull(ja.body(request(null, null)))
        assertEquals("A request is waiting for you", en.title(request(null, null)))
    }

    @Test fun aTeamsNodeIsSilentOrAnswersAgainAndSaysHowManyTeamsWaitWhenMoreThanOne() {
        fun titles(words: NoticeWords) = listOf(false to 1L, false to 3L, true to 1L, true to 3L).map { (isBack, teams) -> words.title(Notice.TeamNode("t", "App", teams, isBack)) }
        assertEquals(
            listOf(
                "チーム App のノードが 24 時間応答していません", "チーム App のノード（計 3 チーム）が 24 時間応答していません",
                "チーム App のノードがまた応答しています", "チーム App のノード（計 3 チーム）がまた応答しています",
            ), titles(ja))
        assertEquals(
            listOf(
                "The node of team App has not answered for 24 hours", "The node of team App (3 teams in all) has not answered for 24 hours",
                "The node of team App answers again", "The node of team App (3 teams in all) answers again",
            ), titles(en))
    }

    @Test fun aReplyADeviceAndATeamsNodeHaveNothingUnderTheirLine() {
        assertNull(en.body(reply("Coder")))
        assertNull(en.body(Notice.Device("t", "Pixel")))
        assertNull(en.body(Notice.TeamNode("t", "App", 1, false)))
    }

    @Test fun theLanguageThatIsNotJapaneseIsEnglish() {
        assertFalse(NoticeWords.forLanguage("fr").title(reply(null)) == ja.title(reply(null)))
    }
}
