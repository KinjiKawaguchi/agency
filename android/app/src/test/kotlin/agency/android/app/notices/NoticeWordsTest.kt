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

    @Test fun aReplyAndADeviceHaveNothingUnderTheirLine() {
        assertNull(en.body(reply("Coder")))
        assertNull(en.body(Notice.Device("t", "Pixel")))
    }

    @Test fun theLanguageThatIsNotJapaneseIsEnglish() {
        assertFalse(NoticeWords.forLanguage("fr").title(reply(null)) == ja.title(reply(null)))
    }
}
