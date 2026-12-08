package agency.android.organization.plugins

import agency.android.client.node.Failure
import agency.android.organization.OrganizationWords
import org.junit.Assert.*
import org.junit.Test

class PluginOutcomeTextTest {
    private val words = OrganizationWords.forLanguage("en")
    private fun say(outcome: PluginOutcome?) = outcomeText(outcome, "The plugin was not added.", words)

    @Test fun aWriteThatIsDoneOrWasNeverStartedSaysNothing() {
        assertNull(say(null)); assertNull(say(PluginOutcome.Done)); assertNull(say(PluginOutcome.Busy))
    }

    @Test fun theSentencesTheAppSaysOfAWriteItDidNotSendOrCannotTell() {
        assertEquals("It is already attached to this unit.", say(PluginOutcome.AlreadyAttached))
        assertEquals("It was changed somewhere else, so nothing was sent. Open it again and try once more.", say(PluginOutcome.Changed))
        assertEquals("The plugins of this unit could not be read just now, so nothing was sent.", say(PluginOutcome.NotRead))
        assertEquals("The answer did not come, so it is not known whether this took effect. The panels are being read again.", say(PluginOutcome.NotKnown))
    }

    @Test fun aFailureIsTheScreensSentenceThenWhatHappenedInTheWebsWords() {
        assertEquals("The plugin was not added. The node cannot be reached. Try again in a moment.", say(PluginOutcome.Failed(Failure.TRANSPORT)))
        assertEquals("The plugin was not added. The node could not answer just now. Try again in a moment.", say(PluginOutcome.Failed(Failure.REJECTED)))
        assertEquals(words.text("app.write.signInExpired"), say(PluginOutcome.Failed(Failure.NOT_ADMITTED)))
        assertEquals("The plugin was not added. The node did not accept it: “too many”", say(PluginOutcome.Refused(409, "too many")))
        assertEquals("The plugin was not added. The node did not accept it: “nope”", say(PluginOutcome.Refused(400, "nope")))
        assertEquals("The plugin was not added. The node did not accept it.", say(PluginOutcome.Refused(409, "")))
        assertEquals("The plugin was not added. The node did not accept it.", say(PluginOutcome.Refused(409, "“ ”")))
        assertEquals("The plugin was not added. ${words.text("app.write.forbidden")}", say(PluginOutcome.Refused(403, "owner only")))
        assertEquals("The plugin was not added. ${words.text("app.write.gone")}", say(PluginOutcome.Refused(404, "no plugin")))
        assertEquals("The plugin was not added. ${words.text("app.write.tooLarge")}", say(PluginOutcome.Refused(413, "")))
        assertEquals("The plugin was not added. ${words.text("app.write.busy")}", say(PluginOutcome.Refused(429, "")))
        assertEquals("The plugin was not added. ${words.text("app.write.notAccepted")}", say(PluginOutcome.Refused(418, "teapot")))
    }

    @Test fun theNodesReasonIsQuotedWithoutQuotationMarksAndCut() {
        assertEquals("said no way", quotableReason("  \"said\" “no” 「way」 "))
        assertEquals("it's fine", quotableReason("it's fine"))
        assertEquals("a’s", quotableReason("a’s"))
        val long = quotableReason("x".repeat(500))
        assertEquals(200, long.codePointCount(0, long.length)); assertTrue(long.endsWith("…"))
        assertEquals("x".repeat(200), quotableReason("x".repeat(200)))
    }
}
