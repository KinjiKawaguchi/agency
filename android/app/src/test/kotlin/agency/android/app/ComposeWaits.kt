package agency.android.app

import androidx.compose.ui.test.junit4.ComposeTestRule
import androidx.compose.ui.test.onAllNodesWithText

/** What the Compose test harness throws when its idle sync runs while a measure pass of the root is under way. */
private const val MEASURE_RACE = "performMeasureAndLayout called during measure layout"

/**
 * One look at the screen: its answer, or `false` when the look did not happen. Every look at the screen runs the harness's idle sync, which in Robolectric can run into a measure pass of the
 * root that is still going and throw [MEASURE_RACE]: an error of the harness about the look, not an answer about the screen. That one error is a look that did not happen; any other
 * error is the test's and goes on.
 */
internal fun lookOrNotYet(look: () -> Boolean): Boolean = try {
    look()
} catch (error: IllegalArgumentException) {
    if (error.message?.contains(MEASURE_RACE) == true) false else throw error
}

/**
 * Waits until the screen shows [text] ([present]) or stops showing it. A look that the harness lost to its measure race is made again, and the wait ends, as ever, with the harness's own
 * timeout when the screen never gets there.
 */
internal fun ComposeTestRule.waitForText(text: String, present: Boolean = true, timeoutMillis: Long = 5_000) =
    waitUntil(timeoutMillis) { lookOrNotYet { onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() == present } }
