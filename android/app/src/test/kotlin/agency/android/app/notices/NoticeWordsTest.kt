package agency.android.app.notices

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test

/** The words are the iPhone's (`PUSH_AGENT_REPLIED` and the rest), and a notice has no field for the words of a reply. */
class NoticeWordsTest {
    private val ja = NoticeWords.forLanguage("ja")
    private val en = NoticeWords.forLanguage("en")

    @Test fun aReplyNamesTheAgentOrNoAgent() {
        assertEquals("エージェント「Coder」が返信しました", ja.title(Notice.Reply("t", "Coder")))
        assertEquals("エージェントが返信しました", ja.title(Notice.Reply("t", null)))
        assertEquals("AI agent “Coder” replied", en.title(Notice.Reply("t", "Coder")))
        assertEquals("An AI agent replied", en.title(Notice.Reply("t", null)))
    }

    @Test fun aDeviceNamesItselfOrNothing() {
        assertEquals("ブラウザやアプリ「Pixel」が追加を待っています", ja.title(Notice.Device("t", "Pixel")))
        assertEquals("ブラウザやアプリが追加を待っています", ja.title(Notice.Device("t", null)))
        assertEquals("Device “Pixel” is waiting to be added", en.title(Notice.Device("t", "Pixel")))
        assertEquals("A device is waiting to be added", en.title(Notice.Device("t", null)))
    }

    @Test fun aRequestSaysItsTeamAndTitleOnlyWhenTheNodeLetsThemOut() {
        assertEquals("あなたを待っているリクエストがあります", ja.title(Notice.Request("t", "App", "Ship it")))
        assertEquals("App: 「Ship it」", ja.body(Notice.Request("t", "App", "Ship it")))
        assertEquals("App: “Ship it”", en.body(Notice.Request("t", "App", "Ship it")))
        assertNull(ja.body(Notice.Request("t", null, null)))
        assertEquals("A request is waiting for you", en.title(Notice.Request("t", null, null)))
    }

    @Test fun aReplyAndADeviceHaveNothingUnderTheirLine() {
        assertNull(en.body(Notice.Reply("t", "Coder")))
        assertNull(en.body(Notice.Device("t", "Pixel")))
    }

    @Test fun theLanguageThatIsNotJapaneseIsEnglish() {
        assertFalse(NoticeWords.forLanguage("fr").title(Notice.Reply("t", null)) == ja.title(Notice.Reply("t", null)))
    }
}
