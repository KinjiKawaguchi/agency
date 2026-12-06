package agency.android.talk

import org.junit.Assert.assertEquals
import org.junit.Test

/** The sentence a composer shows for `MessageTextProblem.HIDDEN`: the web's, in both languages (`android/tools/talk-words.mjs`). */
class MessageTextWordsTest {
    @Test fun aHiddenCharacterIsSaidInTheWebsWords() {
        assertEquals(
            "This message holds a character that cannot be sent: a control character or one that hides or reorders text.",
            TalkWords.forLanguage("en").text("composer.hidden"),
        )
        assertEquals(
            "このメッセージには送れない文字があります。制御文字、または文字の表示を隠したり並べ替えたりする文字です。",
            TalkWords.forLanguage("ja").text("composer.hidden"),
        )
    }
}
