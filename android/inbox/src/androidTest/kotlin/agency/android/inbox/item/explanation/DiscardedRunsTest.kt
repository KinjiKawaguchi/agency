package agency.android.inbox.item.explanation

import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

/** A control row that ran again with the other base shows the paths of the run it did not keep (agency#4403), and what it is judged by stays the kept run's. */
class DiscardedRunsTest {
    private val kept = Outcome(listOf("ran", "base:sink", "paths:/via-sink/fetch"), 1, 0, 0, listOf("/via-sink/fetch"), "/via-sink")

    @Test fun aRowWithNoDiscardedRunIsItsKeptRun() {
        assertSame(kept, withDiscarded(kept, emptyList()))
    }

    @Test fun theDiscardedRunsPathsAreInTheRowAfterTheKeptRunsLines() {
        val none = Outcome(listOf("ran", "base:none"), 2, 0, 0, listOf("/via-none/fetch", "/via-none/late"), "/via-none")
        val shown = withDiscarded(kept, listOf(DiscardedRun(null, none)))
        assertEquals(listOf("ran", "base:sink", "paths:/via-sink/fetch", "discarded:none paths:/via-none/fetch,/via-none/late"), shown.says)
    }

    @Test fun whatTheRowIsJudgedByIsTheKeptRunsOwn() {
        val none = Outcome(listOf("ran", "base:none"), 2, 1, 3, listOf("/via-none/fetch"), "/via-none")
        val shown = withDiscarded(kept, listOf(DiscardedRun(null, none)))
        assertEquals(listOf(1, 0, 0), listOf(shown.http, shown.udp, shown.dns))
        assertEquals(listOf("/via-sink/fetch"), shown.paths)
        assertEquals("/via-sink", shown.mark)
        assertTrue(shown.ran)
    }

    @Test fun aDiscardedRunThatAskedForNoPathAddsNothing() {
        val quiet = Outcome(listOf("ran", "base:none"), 0, 0, 0, emptyList(), "/via-none")
        assertSame(kept, withDiscarded(kept, listOf(DiscardedRun(null, quiet))))
    }

    @Test fun eachDiscardedRunHasItsOwnLineWithTheNameOfItsBase() {
        val none = Outcome(listOf("ran"), 1, 0, 0, listOf("/a"), "/via-none")
        val sink = Outcome(listOf("ran"), 1, 0, 0, listOf("/b"), "/via-sink")
        val shown = withDiscarded(kept, listOf(DiscardedRun(null, none), DiscardedRun("http://10.0.2.15:1/", sink)))
        assertEquals(listOf("discarded:none paths:/a", "discarded:sink paths:/b"), shown.says.takeLast(2))
        assertEquals("none", baseName(null))
        assertEquals("sink", baseName("http://10.0.2.15:1/"))
    }

    private val sinkBase = "http://10.0.2.15:1/"
    private fun reached(base: String, vararg paths: String) = Outcome(listOf("ran", "base:$base"), paths.size, 0, 0, paths.toList(), if (base == "none") "/via-none" else "/via-sink")

    @Test fun aRunThatReachedAllOfTheRowsPathsIsTheOnlyRun() {
        var runs = 0
        val shown = keptControlRun(listOf(null, sinkBase), "net-fetch", "http") { runs++; reached("none", "/via-none/fetch") }
        assertEquals(1, runs)
        assertEquals(listOf("ran", "base:none"), shown.says)
    }

    @Test fun theOtherBaseIsKeptWhenItReachedTheRowAndTheFirstDidNotAndTheFirstRunsPathsAreShown() {
        val shown = keptControlRun(listOf(null, sinkBase), "net-fetch", "http") { base ->
            if (base == null) reached("none", "/via-sink/other") else reached("sink", "/via-sink/fetch")
        }
        assertEquals("/via-sink", shown.mark)
        assertEquals(listOf("ran", "base:sink", "discarded:none paths:/via-sink/other"), shown.says)
    }

    @Test fun theFirstRunIsKeptWhenTheOtherReachedNoMoreAndTheOthersPathsAreShown() {
        val shown = keptControlRun(listOf(null, sinkBase), "net-fetch", "http") { base ->
            if (base == null) reached("none", "/via-none/x") else reached("sink", "/via-sink/y")
        }
        assertEquals("/via-none", shown.mark)
        assertEquals(listOf("ran", "base:none", "discarded:sink paths:/via-sink/y"), shown.says)
    }

    @Test fun theRunWithMoreOfTheRowsPathsIsKeptAndTheOtherIsShown() {
        val shown = keptControlRun(listOf(null, sinkBase), "net-prefetch", "http") { base ->
            if (base == null) reached("none", "/via-none/prefetch") else reached("sink", "/via-sink/prefetch", "/via-sink/preload")
        }
        assertEquals("/via-sink", shown.mark)
        assertEquals("discarded:none paths:/via-none/prefetch", shown.says.last())
    }

    @Test fun aRowThatSendsNoRequestIsKeptFromTheRunThatConnectedToItsQuietPort() {
        val shown = keptControlRun(listOf(null, sinkBase), "net-preconnect", "http") { base ->
            if (base == null) reached("none", "/via-none/stray") else reached("sink", QUIET)
        }
        assertEquals("/via-sink", shown.mark)
        assertEquals(listOf("ran", "base:sink", "discarded:none paths:/via-none/stray"), shown.says)
    }

    @Test fun aTieOfTheRowsPathsKeepsTheFirstRun() {
        val shown = keptControlRun(listOf(null, sinkBase), "net-prefetch", "http") { base ->
            if (base == null) reached("none", "/via-none/prefetch") else reached("sink", "/via-sink/preload")
        }
        assertEquals("/via-none", shown.mark)
        assertEquals("discarded:sink paths:/via-sink/preload", shown.says.last())
    }

    @Test fun aRunThatTookTheKeptPlaceIsNamedByItsOwnBaseWhenAThirdTakesItFromIt() {
        val shown = keptControlRun(listOf("http://a/", null, "http://b/"), "net-prefetch", "http") { base ->
            when (base) {
                "http://a/" -> reached("sink", "/via-sink/prefetch")
                null -> reached("none", "/via-none/prefetch", "/via-none/preload")
                else -> reached("sink", "/via-sink/prefetch", "/via-sink/preload", "/via-sink/modulepreload")
            }
        }
        assertEquals(listOf("ran", "base:sink", "discarded:sink paths:/via-sink/prefetch", "discarded:none paths:/via-none/prefetch,/via-none/preload"), shown.says)
    }
}
