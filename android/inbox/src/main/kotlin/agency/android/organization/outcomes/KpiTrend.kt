package agency.android.organization.outcomes

import agency.android.client.organization.outcomes.KpiSeries
import java.time.LocalDate
import kotlin.math.*

internal data class KpiTrend(val dates: List<String>, val values: List<Double?>, val runs: List<List<Int>>, val max: Double, val listed: Boolean)

/** Missing dates break a stroke; zero is a measurement, and negative measurements use the list. */
internal fun trendOf(series: KpiSeries, until: String, days: Int): KpiTrend {
    val end = LocalDate.parse(until)
    val dates = (0 until days).map { end.minusDays((days - 1 - it).toLong()).toString() }
    val points = series.points.associateBy { it.date }
    val values = dates.map { points[it]?.value }
    val runs = values.indices.fold(emptyList<List<Int>>()) { runs, index ->
        when {
            values[index] == null -> runs
            index > 0 && values[index - 1] != null -> runs.dropLast(1) + listOf(runs.last() + index)
            else -> runs + listOf(listOf(index))
        }
    }
    return KpiTrend(dates, values, runs, niceMax(values.filterNotNull().maxOrNull() ?: 0.0), series.points.any { it.value < 0 })
}
private fun niceMax(value: Double): Double {
    if (value <= 0) return 1.0
    val magnitude = 10.0.pow(floor(log10(value)))
    val scaled = value / magnitude
    return (when { scaled <= 1 -> 1.0; scaled <= 2 -> 2.0; scaled <= 5 -> 5.0; else -> 10.0 }) * magnitude
}
