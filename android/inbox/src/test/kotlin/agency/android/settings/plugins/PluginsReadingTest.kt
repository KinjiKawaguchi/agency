package agency.android.settings.plugins

import agency.android.client.node.Failure
import agency.android.client.organization.plugins.PluginEntry
import agency.android.client.organization.plugins.PluginListRead
import agency.android.client.organization.plugins.PluginSwitch
import agency.android.client.reading.Reading
import org.junit.Assert.*
import org.junit.Test

/** The rules that change what the settings hold of the plugins: the list changes only from the node's answers, and a switch that may have taken effect is not the old state. */
class PluginsReadingStepsTest {
    private fun entry(id: String, isOn: Boolean) = PluginEntry(id, "Plugin $id", "reads $id", isOn, emptyList(), true)
    private val a = entry("a", true)
    private val b = entry("b", false)
    private val known = PluginsHeld().afterRead(Reading.Complete(PluginListRead.Ready(listOf(a, b))), false)

    @Test fun aReadGivesTheListAndCountsTheAnswerAndASignInEndStopsTheReads() {
        assertEquals(listOf(a, b), known.known())
        assertEquals(1, known.answers)
        assertFalse(known.isEnded)
        assertTrue(known.afterRead(Reading.Loading, true).isEnded)
        assertTrue("an ended sign-in stays ended", known.afterRead(known.reading, true).afterRead(known.reading, false).isEnded)
    }

    @Test fun aSwitchIsAskedOnlyOfAPluginTheKnownListHasNotWhileOneIsOutAndNotAfterTheSignInEnded() {
        assertTrue(known.mayAsk("a"))
        assertFalse(known.mayAsk("zzz"))
        assertFalse(PluginsHeld().mayAsk("a"))
        assertFalse(known.asked("a", false).mayAsk("a"))
        assertTrue(known.asked("a", false).mayAsk("b"))
        assertFalse(known.copy(isEnded = true).mayAsk("a"))
        assertFalse(PluginsHeld().afterRead(Reading.Complete(PluginListRead.Denied), false).mayAsk("a"))
        assertFalse(known.copy(reading = Reading.Loading).mayAsk("a"))
    }

    @Test fun aSwitchThatIsOutChangesNothingOfTheListAndIsRememberedWithTheStateAskedFor() {
        val asked = known.asked("b", true)
        assertEquals(mapOf("b" to true), asked.pending)
        assertEquals(known.reading, asked.reading)
    }

    @Test fun theNodesAnswerReplacesThatPluginAndNoOther() {
        val now = entry("b", true).copy(label = "Plugin b renamed")
        val done = known.asked("b", true).afterSwitch("b", PluginSwitch.Done(now), known.answers)
        assertEquals(listOf(a, now), done.known())
        assertTrue(done.pending.isEmpty() && done.failed.isEmpty())
        assertEquals(known.answers, done.answers)
    }

    @Test fun anAnswerForAListThatHasBeenAnsweredSinceIsNeverTakenAndASwitchThatMayHaveTakenEffectMakesTheListReadAgain() {
        val newer = known.afterRead(Reading.Complete(PluginListRead.Ready(listOf(a, entry("b", true)))), false)
        for (result in listOf(PluginSwitch.Done(entry("b", false)), PluginSwitch.NotKnown, PluginSwitch.Refused(404, ""))) {
            val late = newer.asked("b", true).afterSwitch("b", result, known.answers)
            assertNull(result.toString(), late.known())
            assertEquals(result.toString(), Reading.Loading, late.reading)
            assertEquals(newer.rereads + 1, late.rereads)
            assertTrue(late.pending.isEmpty() && late.failed.isEmpty())
            assertTrue("an answer for the list asked before can no longer be taken", late.answers > newer.answers)
        }
    }

    @Test fun anAnswerForAListThatHasBeenAnsweredSinceThatSaysTheSwitchDidNotTakeEffectOnlySettlesTheSwitch() {
        val newer = known.afterRead(Reading.Complete(PluginListRead.Ready(listOf(a, entry("b", true)))), false)
        for (result in listOf(PluginSwitch.Refused(409, "x"), PluginSwitch.Refused(403, ""), PluginSwitch.Failed(Failure.TRANSPORT), PluginSwitch.Failed(Failure.NOT_ADMITTED))) {
            val late = newer.asked("b", true).afterSwitch("b", result, known.answers)
            assertEquals(result.toString(), newer.reading, late.reading)
            assertEquals(newer.rereads, late.rereads)
            assertTrue(late.pending.isEmpty() && late.failed.isEmpty())
        }
    }

    @Test fun aRefusalKeepsTheLineAsItWasAndSaysSo() {
        val refused = known.asked("b", true).afterSwitch("b", PluginSwitch.Refused(409, "x"), known.answers)
        assertEquals(known.known(), refused.known())
        assertEquals(mapOf("b" to SwitchFailure.REFUSED), refused.failed)
        assertEquals(0, refused.rereads)
    }

    @Test fun aPluginTheNodeHasNoMoreMakesTheListReadAgainAndSaysNothingOfTheLine() {
        val gone = known.asked("b", true).afterSwitch("b", PluginSwitch.Refused(404, ""), known.answers)
        assertEquals(Reading.Loading, gone.reading)
        assertEquals(1, gone.rereads)
        assertTrue(gone.failed.isEmpty() && gone.pending.isEmpty())
        assertTrue("an answer for the old list can no longer be taken", gone.answers > known.answers)
    }

    @Test fun aSwitchThatMayHaveTakenEffectIsNotTheOldStateTheListIsNotKnownUntilItIsReadAgain() {
        val unknown = known.asked("b", true).afterSwitch("b", PluginSwitch.NotKnown, known.answers)
        assertEquals(Reading.Loading, unknown.reading)
        assertNull(unknown.known())
        assertEquals(1, unknown.rereads)
        assertEquals(mapOf("b" to SwitchFailure.COULD_NOT_ANSWER), unknown.failed)
        assertTrue(unknown.pending.isEmpty())
        val again = unknown.afterRead(Reading.Complete(PluginListRead.Ready(listOf(a, entry("b", true)))), false)
        assertEquals(listOf(a, entry("b", true)), again.known())
    }

    @Test fun aSwitchOutForAnotherPluginIsNotTakenForTheNewListAfterAnUnknownOutcome() {
        val both = known.asked("a", false).asked("b", true)
        val unknown = both.afterSwitch("b", PluginSwitch.NotKnown, known.answers)
        val late = unknown.afterSwitch("a", PluginSwitch.Done(entry("a", false)), known.answers)
        assertEquals(Reading.Loading, late.reading)
        assertNull(late.known())
        assertTrue(late.pending.isEmpty())
    }

    @Test fun aFailureIsOfTheKindTheNodeAnsweredAndASignInEndStopsTheReads() {
        fun failed(reason: Failure) = known.asked("a", false).afterSwitch("a", PluginSwitch.Failed(reason), known.answers)
        assertEquals(mapOf("a" to SwitchFailure.UNREACHABLE), failed(Failure.TRANSPORT).failed)
        assertEquals(mapOf("a" to SwitchFailure.COULD_NOT_ANSWER), failed(Failure.REJECTED).failed)
        val ended = failed(Failure.NOT_ADMITTED)
        assertEquals(mapOf("a" to SwitchFailure.REFUSED), ended.failed)
        assertTrue(ended.isEnded)
        assertEquals(known.known(), ended.known())
        assertFalse(failed(Failure.TRANSPORT).isEnded)
    }

    @Test fun aNewAskOfTheSwitchClearsTheFailureOfTheLast() {
        val failed = known.asked("a", false).afterSwitch("a", PluginSwitch.Refused(409, ""), known.answers)
        assertTrue(failed.asked("a", false).failed.isEmpty())
    }

    @Test fun theCountOfPluginsThatAreOn() {
        assertEquals(1, pluginsOnCount(listOf(a, b)))
        assertEquals(0, pluginsOnCount(emptyList()))
    }
}
