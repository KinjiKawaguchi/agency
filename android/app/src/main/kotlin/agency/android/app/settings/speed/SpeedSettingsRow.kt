package agency.android.app.settings.speed

import agency.android.app.desk.HostState
import agency.android.client.metrics.MetricsRead
import agency.android.client.reading.Reading
import agency.android.settings.HomeReadState
import agency.android.settings.SettingsReadFailed
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsWords
import agency.android.settings.speed.SpeedPane
import agency.android.settings.speed.boundText
import agency.android.settings.speed.medianOfReads
import agency.android.settings.speed.rememberSpeed
import agency.android.settings.speed.rememberSpeedValue
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import java.util.Locale

/** The node's measurements of the last day, for the row's value: none for a guest, and for a node that cannot give them. */
@Composable
internal fun hostSpeed(state: HostState): HomeReadState<MetricsRead>? = state.metrics?.let { host -> key(host) { rememberSpeedValue(host::metrics) } }

/**
 * The row of the node's response times, the owner's alone: it is left out for a node that refuses the viewer (403, who is not the owner) and until the first answer is known, and kept when a read
 * failed, so that the owner does not lose it in an outage. Its value is the median of the node's own reads over the last day as the bucket it falls in (「5 ミリ秒 以下」), 「測定がありません」 when
 * nothing was measured (never 0 ms) or the node does not measure, a bar while it is read, and 「読み込めません」 when it could not be. The row says only what the node measured: this app measures
 * nothing of its own.
 */
internal fun speedSettingsRow(speed: HomeReadState<MetricsRead>?, state: HostState, words: SettingsWords, locale: Locale): SettingsRow? {
    val reading = speed?.reading ?: return null
    val title = words.text("rows.speed")
    val about = words.text("about.speed")
    val source = state.metrics ?: return null
    val value: Reading<String, Nothing> = when (reading) {
        Reading.Loading -> Reading.Loading
        is Reading.Complete -> when (val read = reading.value) {
            MetricsRead.Denied -> return null
            MetricsRead.Unmeasured -> Reading.Complete(words.text("values.notMeasured"))
            is MetricsRead.Ready -> Reading.Complete(medianOfReads(read.metrics)?.let { boundText(it, words, locale) } ?: words.text("values.notMeasured"))
        }
        is Reading.Partial, is Reading.Unreadable -> Reading.Unreadable(emptyList())
    }
    return SettingsRow("speed", title, about, value) {
        when (reading) {
            Reading.Loading -> Unit
            is Reading.Complete -> SpeedPane(rememberSpeed(source::metrics), words, Modifier.weight(1f))
            is Reading.Partial, is Reading.Unreadable -> SettingsReadFailed(words, speed.retry)
        }
    }
}
