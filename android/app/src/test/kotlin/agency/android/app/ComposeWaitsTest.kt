package agency.android.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/** A look that the harness lost to its measure race is "not yet"; every other error, and every answer, stands. */
class ComposeWaitsTest {
    private val race = IllegalArgumentException("performMeasureAndLayout called during measure layout")

    @Test fun anAnswerIsTheAnswerWhateverItIs() {
        assertTrue(lookOrNotYet { true })
        assertFalse(lookOrNotYet { false })
    }

    @Test fun theMeasureRaceIsALookThatDidNotHappen() {
        assertFalse(lookOrNotYet { throw race })
    }

    @Test fun aWaitLooksAgainAfterTheRaceUntilTheScreenAnswers() {
        var looks = 0
        val answers = generateSequence { lookOrNotYet { if (++looks <= 2) throw race else true } }.take(3).toList()
        assertEquals(listOf(false, false, true), answers)
    }

    @Test fun anyOtherErrorStandsWithItsOwnWords() {
        try {
            lookOrNotYet { throw IllegalArgumentException("something else") }
            fail("another IllegalArgumentException must not be taken for the race")
        } catch (error: IllegalArgumentException) {
            assertEquals("something else", error.message)
        }
        try {
            lookOrNotYet { throw IllegalStateException("performMeasureAndLayout called during measure layout") }
            fail("only an IllegalArgumentException is the race")
        } catch (error: IllegalStateException) {
            assertTrue(error.message!!.contains("performMeasureAndLayout"))
        }
        try {
            lookOrNotYet { throw IllegalArgumentException() }
            fail("an error with no message is not the race")
        } catch (error: IllegalArgumentException) {
            assertEquals(null, error.message)
        }
    }
}
