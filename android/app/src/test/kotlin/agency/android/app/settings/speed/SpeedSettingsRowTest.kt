package agency.android.app.settings.speed

import agency.android.app.admission.MetricsHomeNode
import agency.android.app.desk.HostState
import agency.android.client.metrics.*
import agency.android.client.reading.Failure
import agency.android.client.reading.Reading
import agency.android.settings.HomeReadState
import agency.android.settings.SettingsWords
import java.time.Instant
import java.util.Locale
import org.junit.Assert.*
import org.junit.Test

/** The speed row is the owner's alone: left out for a guest or a node that cannot give it, for a node that refuses the viewer, and until the first answer; its value is the median of the in-node reads. */
class SpeedSettingsRowTest {
    private val words = SettingsWords.forLanguage("ja")
    private val host = HostState(metrics = MetricsHomeNode { error("not read in this test") })
    private fun at(vararg counts: Pair<Int, Long>): List<Long> = List(BUCKET_COUNT) { index -> counts.firstOrNull { it.first == index }?.second ?: 0L }
    private fun series(inNodeRead: Boolean, buckets: List<Long>) =
        LatencySeries(SeriesKind.SERVE, "GET /a", "2xx", "desk", null, null, inNodeRead, buckets.sum(), 0, 0.0, buckets, null, null, null, emptyList())
    private fun ready(vararg list: LatencySeries) = Reading.Complete<MetricsRead>(MetricsRead.Ready(Metrics(Instant.EPOCH, Instant.EPOCH, Instant.EPOCH, null, emptyList(), list.toList())))
    private fun row(reading: Reading<MetricsRead, Nothing>, state: HostState = host) = speedSettingsRow(HomeReadState(reading) {}, state, words, Locale.JAPAN)

    @Test fun aGuestOrANodeThatCannotGiveItHasNoRow() {
        assertNull(speedSettingsRow(null, host, words, Locale.JAPAN))
        assertNull(row(ready(), HostState()))
    }

    @Test fun aNodeThatRefusesTheViewerHasNoRowAndANodeThatDoesNotMeasureSaysNotMeasured() {
        assertNull(row(Reading.Complete(MetricsRead.Denied)))
        assertEquals(Reading.Complete("測定がありません"), row(Reading.Complete(MetricsRead.Unmeasured))!!.value)
    }

    @Test fun theValueIsTheMedianOfTheInNodeReadsAsTheBucketItFallsIn() {
        val shown = row(ready(series(true, at(2 to 10L)), series(false, at(10 to 100L))))!!
        assertEquals("speed", shown.id)
        assertEquals("ノードの応答速度", shown.title)
        assertEquals("ノードが測った速さです。", shown.about)
        assertEquals(Reading.Complete("5 ミリ秒 以下"), shown.value)
    }

    @Test fun noInNodeReadIsNotMeasuredNeverZeroMilliseconds() {
        assertEquals(Reading.Complete("測定がありません"), row(ready())!!.value)
        assertEquals(Reading.Complete("測定がありません"), row(ready(series(false, at(2 to 10L))))!!.value)
    }

    @Test fun aReadInProgressIsABarAndAFailureKeepsTheRowWithItsValueUnreadable() {
        assertEquals(Reading.Loading, row(Reading.Loading)!!.value)
        assertTrue(row(Reading.Unreadable(listOf(Failure("TRANSPORT"))))!!.value is Reading.Unreadable)
    }
}
