package agency.android.app.talk.host

import agency.android.talk.TalkWords
import org.junit.Assert.assertEquals
import org.junit.Test

class MessageHostWordsCriteriaTest {
    @Test fun unreadableStoreNamesTheKeptMessagesAndWhySendingIsOff() {
        assertEquals("このアプリに残したメッセージを読み込めませんでした。読み込めるまで、送れません。書いた内容は残してあります。",
            TalkWords.forLanguage("ja").text("host.unreadable"))
        assertEquals("The messages kept in this app could not be read. You cannot send until they are. What you wrote is kept.",
            TalkWords.forLanguage("en").text("host.unreadable"))
    }
    @Test fun unknownPostNeverClaimsDeliveryOrPromisesAutomaticResend() {
        assertEquals("このメッセージは、ホームノードに届いている場合があります。自動では送り直しません。送り直す前に、チャットを読み直してください。",
            TalkWords.forLanguage("ja").text("host.unexpected"))
        assertEquals("The message may have reached the home node. It is not sent again by itself. Read the conversation before sending again.",
            TalkWords.forLanguage("en").text("host.unexpected"))
    }
}
