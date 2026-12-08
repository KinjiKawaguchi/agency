package agency.android.organization.outcomes

import agency.android.client.organization.outcomes.KpiSeries
import agency.android.organization.OrganizationWords
import agency.android.organization.budget.Muted
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import java.time.LocalDate

private val PLOT_HEIGHT = 120.dp

/**
 * The trend of one KPI over the period, a line over its days with a zero floor: a day with no number breaks the line, and the last number
 * has a larger marker, and every day with a number is marked, for the line does not reach a day alone. Touching or dragging over the plot says the day's number. A KPI with a negative number is listed instead, as the web does:
 * the chart has no room below zero.
 */
@Composable
internal fun OutcomeTrend(series: KpiSeries, until: LocalDate, days: Int, ui: OutcomeUi) {
    if (series.points.any { it.value < 0 }) NumberList(series, ui) else TrendChart(series, daysEnding(until, days), ui)
}

@Composable
private fun NumberList(series: KpiSeries, ui: OutcomeUi) = Column(
    Modifier.testTag("outcome-list-${series.kpi.id}").semantics { contentDescription = ui.words.text("outcomes.listed") },
    verticalArrangement = Arrangement.spacedBy(2.dp)) {
    series.points.forEach { point ->
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Muted(ui.format.day(LocalDate.parse(point.date)))
            Text(ui.format.value(series.kpi, point.value), style = MaterialTheme.typography.bodyMedium)
        }
    }
}

@Composable
private fun TrendChart(series: KpiSeries, dates: List<LocalDate>, ui: OutcomeUi) {
    val byDate = remember(series) { series.points.associate { LocalDate.parse(it.date) to it.value } }
    val values = remember(series, dates) { dates.map { byDate[it] } }
    val max = remember(series) { niceMax(series.points.maxOf { it.value }) }
    var picked by remember(series) { mutableStateOf<Int?>(null) }
    val label = ui.words.text("outcomes.trend", "label" to series.kpi.label)
    val line = MaterialTheme.colorScheme.primary
    val grid = MaterialTheme.colorScheme.outlineVariant
    val cursor = MaterialTheme.colorScheme.onSurfaceVariant
    Column(Modifier.testTag("outcome-trend-${series.kpi.id}"), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Axis(listOf(max, max / 2, 0.0).map { ui.format.axis(series.kpi, it) })
            Canvas(Modifier.weight(1f).height(PLOT_HEIGHT).semantics { contentDescription = label }
                .pointerInput(dates.size) {
                    awaitEachGesture {
                        val down = awaitFirstDown()
                        picked = indexAt(down.position.x, size.width.toFloat(), dates.size)
                        do {
                            val event = awaitPointerEvent()
                            event.changes.firstOrNull()?.let { picked = indexAt(it.position.x, size.width.toFloat(), dates.size) }
                        } while (event.changes.any { it.pressed })
                    }
                }) {
                listOf(0f, 0.5f, 1f).forEach { drawLine(grid, Offset(0f, size.height * it), Offset(size.width, size.height * it), 1.dp.toPx()) }
                fun at(index: Int, value: Double) = Offset(size.width * centreOf(index, dates.size), size.height * (1f - (value / max).coerceAtMost(1.0).toFloat()))
                val path = Path()
                var isBroken = true
                values.forEachIndexed { index, value ->
                    if (value == null) { isBroken = true; return@forEachIndexed }
                    val point = at(index, value)
                    if (isBroken) path.moveTo(point.x, point.y) else path.lineTo(point.x, point.y)
                    isBroken = false
                }
                drawPath(path, line, style = Stroke(2.dp.toPx()))
                // A day with a number between days with none has no line to it: each such day is marked, the last one larger.
                values.forEachIndexed { index, value -> value?.let { drawCircle(line, 2.5.dp.toPx(), at(index, it)) } }
                values.indexOfLast { it != null }.takeIf { it >= 0 }?.let { last -> values[last]?.let { drawCircle(line, 4.dp.toPx(), at(last, it)) } }
                picked?.let { index ->
                    val x = size.width * centreOf(index, dates.size)
                    drawLine(cursor, Offset(x, 0f), Offset(x, size.height), 1.dp.toPx())
                    values[index]?.let { drawCircle(line, 5.dp.toPx(), at(index, it)) }
                }
            }
        }
        DateRow(dates, ui)
        picked?.let { index ->
            Text("${ui.format.day(dates[index])}: ${values[index]?.let { ui.format.value(series.kpi, it) } ?: ui.words.text("outcomes.chartNoData")}",
                Modifier.testTag("outcome-picked-${series.kpi.id}"), style = MaterialTheme.typography.bodyMedium)
        }
    }
}

/** The day under a touch: the slot the touch is over. */
private fun indexAt(x: Float, width: Float, count: Int): Int = (x / width * count).toInt().coerceIn(0, count - 1)

/** The values of the axis, the top first, written beside the plot. */
@Composable
private fun Axis(ticks: List<String>) = Column(Modifier.height(PLOT_HEIGHT).width(IntrinsicSize.Max), verticalArrangement = Arrangement.SpaceBetween,
    horizontalAlignment = Alignment.End) {
    ticks.forEach { Text(it, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.End) }
}

/** The first, middle and last day under the plot. */
@Composable
private fun DateRow(dates: List<LocalDate>, ui: OutcomeUi) {
    val written = listOf(dates.first(), dates[(dates.size - 1) / 2], dates.last()).map(ui.format::day)
    Row(Modifier.fillMaxWidth().padding(start = 40.dp), horizontalArrangement = Arrangement.SpaceBetween) {
        written.forEach { Text(it, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant) }
    }
}
