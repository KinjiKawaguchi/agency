package agency.android.settings.speed

import agency.android.client.metrics.*
import agency.android.settings.SettingsWords
import java.time.Instant
import java.util.Locale
import org.junit.Assert.*
import org.junit.Test

/** The words of the speed row, in the web's Japanese: a time as the bucket it falls in, the budget's verdict, the objectives, and a group by its name. */
class SpeedWordsTest {
    private val ja = SettingsWords.forLanguage("ja")
    private val en = SettingsWords.forLanguage("en")
    private fun at(vararg counts: Pair<Int, Long>): List<Long> = List(BUCKET_COUNT) { index -> counts.firstOrNull { it.first == index }?.second ?: 0L }
    private fun series(name: String, buckets: List<Long>, group: String = "desk") =
        LatencySeries(SeriesKind.SERVE, name, "2xx", group, null, null, true, buckets.sum(), 0, 0.0, buckets, null, null, null, emptyList())

    @Test fun aDurationIsMillisecondsBelowASecondAndSecondsFromIt() {
        assertEquals("5 ミリ秒", durationText(5.0, ja, Locale.JAPAN))
        assertEquals("999 ミリ秒", durationText(999.0, ja, Locale.JAPAN))
        assertEquals("1 秒", durationText(1000.0, ja, Locale.JAPAN))
        assertEquals("2.5 秒", durationText(2500.0, ja, Locale.JAPAN))
        assertEquals("30 秒", durationText(30_000.0, ja, Locale.JAPAN))
    }

    @Test fun aBoundIsAtMostItsBucketAndBeyondIsSlowerThanTheLastBound() {
        assertEquals("100 ミリ秒 以下", boundText(Bound.AtMost(100), ja, Locale.JAPAN))
        assertEquals("2.5 秒 以下", boundText(Bound.AtMost(2500), ja, Locale.JAPAN))
        assertEquals("30 秒 より遅い", boundText(Bound.Beyond, ja, Locale.JAPAN))
        assertEquals(en.text("speed.slowerThan", "value" to en.text("speed.seconds", "count" to "30")), boundText(Bound.Beyond, en, Locale.US))
    }

    @Test fun thePeriodsAreTheWebsWords() {
        assertEquals("直近 1 日", periodText(1, ja))
        assertEquals("直近 7 日", periodText(7, ja))
        assertEquals("直近 30 日", periodText(30, ja))
    }

    @Test fun theBudgetsVerdictIsWithinOverOrUndeterminedAndNoReadsSaysSo() {
        val within = rowOf("r", listOf(series("GET /a", at(3 to 10L))))
        assertEquals("上限の内です: p95 は 10 ミリ秒 以下。", budgetVerdictText(within, 100.0, ja, Locale.JAPAN))
        val over = rowOf("r", listOf(series("GET /a", at(8 to 10L))))
        assertEquals("上限を超えています: p95 は 500 ミリ秒 以下。", budgetVerdictText(over, 100.0, ja, Locale.JAPAN))
        assertEquals("上限に対して判断できません: p95 は 500 ミリ秒 以下 で、上限の 300 ミリ秒 はその範囲の中にあります。", budgetVerdictText(over, 300.0, ja, Locale.JAPAN))
        assertEquals("この期間は、ノード内の読み取りが計測されていません。", budgetVerdictText(null, 100.0, ja, Locale.JAPAN))
        assertEquals("この期間は、ノード内の読み取りが計測されていません。", budgetVerdictText(rowOf("r", emptyList()), 100.0, ja, Locale.JAPAN))
    }

    @Test fun anObjectiveSaysItsTargetItsStateAndWhatWasMeasuredWhenTheNodeGaveIt() {
        val met = objectiveLine(Objective("desk", 100.0, ObjectiveState.MET, 50.0), ja, Locale.JAPAN)
        assertEquals(ObjectiveLine("インボックス: p95 100 ミリ秒 以下", "達成", "計測値: 50 ミリ秒 以下。"), met)
        assertNull(objectiveLine(Objective("desk", 100.0, ObjectiveState.NOT_MET, null), ja, Locale.JAPAN).measured)
        assertEquals("未達", objectiveLine(Objective("desk", 100.0, ObjectiveState.NOT_MET, null), ja, Locale.JAPAN).state)
        assertEquals("この応答時間の目標に対して判断できません", objectiveLine(Objective("desk", 100.0, ObjectiveState.UNDETERMINED, null), ja, Locale.JAPAN).state)
        assertEquals("まだ判断できません", objectiveLine(Objective("desk", 100.0, ObjectiveState.UNKNOWN, null), ja, Locale.JAPAN).state)
    }

    @Test fun aGroupIsNamedAsTheWebNamesItAndOtherwiseByItsOwnWordMadePrintable() {
        assertEquals("インボックス", groupName("desk", ja))
        assertEquals("使用量", groupName("usage", ja))
        assertEquals("newthing", groupName("newthing", ja))
        assertEquals("a?b", groupName("a‮b", ja))
    }

    @Test fun theRowsValueIsTheMedianOfTheInNodeReadsAndNoneWhenNothingWasRead() {
        val metrics = { list: List<LatencySeries> -> Metrics(Instant.EPOCH, Instant.EPOCH, Instant.EPOCH, null, emptyList(), list) }
        assertEquals(Bound.AtMost(5), medianOfReads(metrics(listOf(series("GET /a", at(2 to 10L))))))
        assertNull(medianOfReads(metrics(emptyList())))
    }
}
