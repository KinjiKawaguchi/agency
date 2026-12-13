package agency.android.inbox.item.explanation.page

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.*
import org.junit.Test

/** The life of a page as the web lives it: the same words from the host, the same waits, the same reload. */
class PagePhaseTest {
    private val start = PageRun.starting(1_000)

    @Test fun aRunStartsWaitingAndNothingElseOfItIsFinished() {
        assertEquals(PagePhase.Waiting, start.phase)
        assertFalse(start.isFinished)
        assertEquals(1_000L, start.startedAt)
    }

    @Test fun thePageDrawnWhileWaitingIsRunningFromThatMoment() {
        val running = start.after(PageWord.DRAWN, 3_000)
        assertEquals(PagePhase.Running, running.phase)
        assertEquals(3_000L, running.lastBeatAt)
        assertEquals(1_000L, running.startedAt)
        assertEquals("a second drawn word changes nothing", running, running.after(PageWord.DRAWN, 4_000))
    }

    @Test fun aBeatCountsOnlyWhileRunning() {
        assertEquals("not yet drawn", start, start.after(PageWord.BEAT, 2_000))
        val running = start.after(PageWord.DRAWN, 3_000)
        assertEquals(4_500L, running.after(PageWord.BEAT, 4_500).lastBeatAt)
        assertEquals(PagePhase.Running, running.after(PageWord.BEAT, 4_500).phase)
    }

    @Test fun theReadyWordChangesNothingHere() {
        assertEquals(start, start.after(PageWord.READY, 2_000))
        val running = start.after(PageWord.DRAWN, 3_000)
        assertEquals(running, running.after(PageWord.READY, 4_000))
    }

    @Test fun aPageThatMovesItsFrameIsEndedWhetherWaitingOrRunning() {
        assertEquals(PagePhase.Ended(EndedBy.MOVED), start.after(PageWord.MOVED, 2_000).phase)
        assertEquals(PagePhase.Ended(EndedBy.MOVED), start.after(PageWord.DRAWN, 2_000).after(PageWord.MOVED, 3_000).phase)
    }

    @Test fun aFinishedRunTakesNothingMore() {
        val finished = listOf(
            start.after(PageWord.MOVED, 2_000), start.at(1_000 + DRAW_WAIT_MS), start.endedBy(PageUnavailable.NO_SURFACE), start.endedBy(null),
        )
        for (run in finished) {
            assertTrue(run.isFinished)
            for (word in PageWord.entries) assertEquals(word.name, run, run.after(word, 90_000))
            assertEquals(run, run.at(900_000))
            assertEquals(run, run.endedBy(PageUnavailable.BAD_REQUEST))
            assertEquals(run, run.endedBy(null))
        }
    }

    @Test fun aPageNotDrawnWithinTheWaitIsSlowAtExactlyTheWait() {
        assertEquals(PagePhase.Waiting, start.at(1_000 + DRAW_WAIT_MS - 1).phase)
        assertEquals(PagePhase.Ended(EndedBy.SLOW), start.at(1_000 + DRAW_WAIT_MS).phase)
        assertEquals(10_000L, DRAW_WAIT_MS)
    }

    @Test fun aPageDrawnInTimeIsNotSlowWhateverTheClockSays() {
        val running = start.after(PageWord.DRAWN, 9_999)
        assertEquals(PagePhase.Running, running.at(1_000 + DRAW_WAIT_MS).phase)
    }

    @Test fun aDrawnPageThatIsSilentForLongerThanTheSilenceIsHungAndAtTheSilenceIsNot() {
        val running = start.after(PageWord.DRAWN, 3_000)
        assertEquals(PagePhase.Running, running.at(3_000 + SILENCE_MS).phase)
        assertEquals(PagePhase.Ended(EndedBy.HUNG), running.at(3_000 + SILENCE_MS + 1).phase)
        assertEquals(5_000L, SILENCE_MS)
    }

    @Test fun aBeatPutsOffTheSilence() {
        val beaten = start.after(PageWord.DRAWN, 3_000).after(PageWord.BEAT, 7_000)
        assertEquals(PagePhase.Running, beaten.at(7_000 + SILENCE_MS).phase)
        assertEquals(PagePhase.Ended(EndedBy.HUNG), beaten.at(7_000 + SILENCE_MS + 1).phase)
    }

    @Test fun aHostThatEndsWithAReasonRefusesAndOneThatEndsWithNoneStoppedAnswering() {
        for (reason in PageUnavailable.entries) assertEquals(reason.name, PagePhase.Refused, start.endedBy(reason).phase)
        assertEquals(PagePhase.Ended(EndedBy.HUNG), start.endedBy(null).phase)
        assertEquals(PagePhase.Ended(EndedBy.HUNG), start.after(PageWord.DRAWN, 2_000).endedBy(null).phase)
    }

    @Test fun theSecondsLeftToReloadCountAPartOfASecondAsTheWholeAndNeverGoBelowZero() {
        assertEquals(60, secondsUntilReload(0, 0))
        assertEquals(60, secondsUntilReload(0, 1))
        assertEquals(59, secondsUntilReload(0, 1_000))
        assertEquals(1, secondsUntilReload(0, 59_000))
        assertEquals(1, secondsUntilReload(0, 59_999))
        assertEquals(0, secondsUntilReload(0, 60_000))
        assertEquals(0, secondsUntilReload(0, 600_000))
        assertEquals(30, secondsUntilReload(10_000, 40_000))
        assertEquals(60_000L, RELOAD_EVERY_MS)
    }

    @Test fun everyFinishedPhaseHasANoteAndTheOthersHaveNone() {
        assertNull(noteKeyOf(PagePhase.Waiting))
        assertNull(noteKeyOf(PagePhase.Running))
        assertEquals("explanation.pageNotDrawn", noteKeyOf(PagePhase.Refused))
        assertEquals("explanation.pageEnded", noteKeyOf(PagePhase.Ended(EndedBy.HUNG)))
        assertEquals("explanation.pageMoved", noteKeyOf(PagePhase.Ended(EndedBy.MOVED)))
        assertEquals("explanation.pageSlow", noteKeyOf(PagePhase.Ended(EndedBy.SLOW)))
    }

    @Test fun everyWordOfTheScreenIsInBothLanguagesAndTheTemplatesKeepTheirNames() {
        for (language in listOf("en", "ja")) {
            val words = Json.parseToJsonElement(javaClass.getResource("/agency/inbox/$language.json")!!.readText()).jsonObject
            fun word(key: String) = (words[key] ?: error("$language lacks $key")).jsonPrimitive.content
            val notes = listOf(PagePhase.Refused, PagePhase.Ended(EndedBy.HUNG), PagePhase.Ended(EndedBy.MOVED), PagePhase.Ended(EndedBy.SLOW)).map { noteKeyOf(it)!! }
            for (key in notes + listOf("explanation.pageDrawing", "explanation.pageLoadAgain")) assertTrue("$language $key", word(key).isNotBlank())
            assertTrue(language, "{author}" in word("explanation.page"))
            assertTrue(language, "{seconds}" in word("explanation.pageLoadAgainIn"))
            assertEquals(notes.size, notes.toSet().size)
        }
    }
}
