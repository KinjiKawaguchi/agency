package agency.android.inbox.item.explanation

import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import org.junit.Assert.*
import org.junit.Test

class StallTimerTest {
    @Test fun aBlockOnTheAppThreadFailsThePageCheck() {
        val main = Handler(Looper.getMainLooper())
        val delay = checkNotNull(StallTimer(main).measure {
            main.post { SystemClock.sleep(300) }
        })
        assertTrue(delay.toString(), delay.stalled)
        assertNotNull(delay.stack)
    }

    @Test fun onlyTheTimeWhenBothThreadsWereLateIsShared() {
        val main = listOf(Delay(100, 276))
        val emulator = listOf(Delay(0, 100), Delay(276, 500))
        assertEquals(176L, worstDelay(main, emulator, emptyMap())!!.appMillis)
        assertFalse(worstDelay(main, listOf(Delay(93, 280)), emptyMap())!!.stalled)
    }

    @Test fun theAppStillFailsAtOneHundredMillisecondsAfterSharedPauses() {
        val emulator = listOf(Delay(40, 121), Delay(140, 170), Delay(251, 301))
        fun measured(end: Long) = worstDelay(listOf(Delay(100, end)), emulator, emptyMap())!!
        assertFalse(measured(250).stalled)
        assertTrue(measured(251).stalled)
        assertEquals(100L, measured(276).appMillis)
        assertTrue(measured(276).stalled)
    }

    @Test fun theLongestWallDelayDoesNotHideAShorterAppStall() {
        val main = listOf(Delay(10, 310), Delay(500, 600))
        val worst = worstDelay(main, listOf(Delay(10, 310)), mapOf(500L to "blocked"))
        assertEquals(ThreadDelay(Delay(500, 600), 0, "blocked"), worst)
    }

    @Test fun aBusyAppGetsNoCreditForStarvingTheControl() {
        val starved = listOf(Delay(100, 276))
        fun measured(cpu: Long) = worstDelay(listOf(Delay(100, 276, cpu)), starved, emptyMap())!!
        assertFalse(measured(99).stalled)
        assertTrue(measured(100).stalled)
        assertEquals(176L, measured(185).appMillis)
    }
}
