package agency.android.settings.speed

import agency.android.client.metrics.*
import agency.android.client.reading.Failure
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.settings.SettingsWords
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.time.Instant
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "ja-w390dp-h844dp")
class SpeedPaneTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("ja")
    private val chosen = mutableListOf<Int>()
    private var retried = 0
    private fun at(vararg counts: Pair<Int, Long>): List<Long> = List(BUCKET_COUNT) { index -> counts.firstOrNull { it.first == index }?.second ?: 0L }
    private fun series(name: String, group: String, buckets: List<Long>, errors: Long = 0) =
        LatencySeries(SeriesKind.SERVE, name, "2xx", group, null, null, true, buckets.sum(), errors, 0.0, buckets, null, null, null, emptyList())
    private fun metrics(budget: Double? = 100.0, objectives: List<Objective> = emptyList(), vararg list: LatencySeries) =
        Metrics(Instant.EPOCH, Instant.EPOCH, Instant.EPOCH, budget, objectives, list.toList())
    private fun show(reading: Reading<MetricsRead, Nothing>, days: Int = 1) =
        compose.setContent { InboxTheme { SpeedPane(SpeedState(days, reading, { chosen += it }, { retried++ }), words) } }
    private fun ready(m: Metrics) = Reading.Complete<MetricsRead>(MetricsRead.Ready(m))

    @Test fun theBudgetObjectivesAndGroupsAreDrawnFromWhatTheNodeMeasured() {
        show(ready(metrics(100.0, listOf(Objective("desk", 100.0, ObjectiveState.MET, 50.0)),
            series("GET /a", "desk", at(8 to 10L), errors = 2), series("GET /b", "teams", at(2 to 30L)))))
        compose.onNodeWithTag("speed-verdict").assertTextEquals("上限を超えています: p95 は 500 ミリ秒 以下。")
        compose.onAllNodesWithTag("speed-over").assertCountEquals(1)
        compose.onNodeWithTag("speed-objective").assertExists()
        compose.onNodeWithText("インボックス: p95 100 ミリ秒 以下").assertExists()
        compose.onNodeWithTag("speed-group-teams").assertExists()
        compose.onNodeWithTag("speed-group-desk").assertExists()
        compose.onNodeWithText("p50 5 ミリ秒 以下 / p95 5 ミリ秒 以下 / p99 5 ミリ秒 以下").assertExists()
    }

    @Test fun noBudgetNoObjectivesAndNoRowsOfAnEmptyPeriodAreDrawnAsNothingButTheLineThatSaysSo() {
        show(ready(metrics(budget = null)))
        compose.onNodeWithTag("speed-none").assertTextEquals("この期間は、まだ何も計測されていません。")
        compose.onNodeWithTag("speed-budget").assertDoesNotExist()
        compose.onNodeWithTag("speed-objectives").assertDoesNotExist()
    }

    @Test fun withNoBudgetTheBudgetCardIsLeftOutAndGroupsStay() {
        show(ready(metrics(budget = null, list = arrayOf(series("GET /a", "desk", at(2 to 3L))))))
        compose.onNodeWithTag("speed-budget").assertDoesNotExist()
        compose.onNodeWithTag("speed-group-desk").assertExists()
    }

    @Test fun thePeriodsAreOfferedTheChosenOneIsSelectedAndAnotherIsChosenByItsButton() {
        show(ready(metrics(budget = null)), days = 7)
        compose.onNodeWithTag("speed-period-7").assertIsSelected()
        compose.onNodeWithTag("speed-period-1").assertIsNotSelected()
        compose.onNodeWithTag("speed-period-30").performClick()
        assertEquals(listOf(30), chosen)
        compose.onNodeWithTag("speed-period-1").assertTextEquals("直近 1 日")
    }

    @Test fun whileTheNodeIsAskedABarStandsWhereTheNumbersWereAndNoNumberIsDrawn() {
        show(Reading.Loading)
        compose.onNodeWithTag("speed-loading").assertExists()
        compose.onNodeWithTag("speed-group-desk").assertDoesNotExist()
        compose.onNodeWithTag("speed-period-1").assertExists()
    }

    @Test fun aNodeThatDoesNotMeasureSaysSoInOneLine() {
        show(Reading.Complete(MetricsRead.Unmeasured))
        compose.onNodeWithTag("speed-unavailable").assertTextEquals("このノードは、まだ応答時間を計測しません。")
    }

    @Test fun aFailedReadSaysSoWithTheWayToReadAgain() {
        show(Reading.Unreadable(listOf(Failure("TRANSPORT"))))
        compose.onNodeWithText(words.text("failed.retry")).performClick()
        assertEquals(1, retried)
    }
}
