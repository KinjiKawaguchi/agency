package agency.android.organization.outcomes

import agency.android.client.organization.outcomes.KpiSeries
import agency.android.organization.OrganizationWords
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
internal fun KpiCourse(series: KpiSeries, until: String, days: Int, language: String) {
    val model = trendOf(series, until, days)
    val words = OrganizationWords.forLanguage(language)
    if (model.listed) {
        Column(Modifier.fillMaxWidth().semantics { contentDescription = words.text("outcomes.listed") }) {
            series.points.forEach { point -> Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Text(kpiDate(point.date, language, short = true), fontSize = 12.sp)
                Text(kpiValue(point.value, series.kpi, language), fontSize = 14.sp)
            } }
        }
    } else TrendPlot(series, model, words, language)
}
@Composable
private fun TrendPlot(series: KpiSeries, model: KpiTrend, words: OrganizationWords, language: String) {
    var selected by remember(model) { mutableIntStateOf(model.values.indexOfLast { it != null }.coerceAtLeast(0)) }
    var showTip by remember(model) { mutableStateOf(false) }
    val color = if (MaterialTheme.colorScheme.surface.luminance() < .5f) Color(0xFF3987E5) else Color(0xFF2A78D6)
    val border = MaterialTheme.colorScheme.outlineVariant
    fun description(index: Int): String = "${kpiDate(model.dates[index], language, short = true)}: " +
        (model.values[index]?.let { kpiValue(it, series.kpi, language) } ?: words.text("outcomes.chartNoData"))
    Column(Modifier.fillMaxWidth().semantics { contentDescription = words.text("outcomes.trend", "label" to series.kpi.label) }) {
        if (showTip) Text(description(selected), fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Row(Modifier.fillMaxWidth().height(160.dp)) {
            Column(Modifier.width(64.dp).fillMaxHeight(), verticalArrangement = Arrangement.SpaceBetween) {
                Text(kpiAxis(model.max, series.kpi, language), fontSize = 10.sp)
                Text(kpiAxis(model.max / 2, series.kpi, language), fontSize = 10.sp)
                Text(kpiAxis(0.0, series.kpi, language), fontSize = 10.sp)
            }
            Canvas(Modifier.weight(1f).fillMaxHeight().pointerInput(model) {
                detectTapGestures { showTip = true; selected = (it.x / size.width * model.dates.size).toInt().coerceIn(model.dates.indices) }
            }.semantics {
                contentDescription = description(selected)
                progressBarRangeInfo = ProgressBarRangeInfo(selected.toFloat(), 0f..model.dates.lastIndex.toFloat(), model.dates.size - 2)
                setProgress { showTip = true; selected = it.toInt().coerceIn(model.dates.indices); true }
            }) {
                for (fraction in listOf(0f, .5f, 1f)) drawLine(border, Offset(0f, size.height * fraction), Offset(size.width, size.height * fraction))
                fun at(index: Int): Offset = Offset((index + .5f) / model.dates.size * size.width,
                    (1 - (model.values[index]!! / model.max).coerceIn(0.0, 1.0)).toFloat() * size.height)
                model.runs.forEach { run -> run.zipWithNext().forEach { (first, next) -> drawLine(color, at(first), at(next), 2.dp.toPx()) } }
                model.values.indexOfLast { it != null }.takeIf { it >= 0 }?.let { drawCircle(color, 3.dp.toPx(), at(it)) }
            }
        }
        Row(Modifier.fillMaxWidth().padding(start = 64.dp), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(kpiDate(model.dates.first(), language, short = true), fontSize = 10.sp)
            Text(kpiDate(model.dates.last(), language, short = true), fontSize = 10.sp)
        }
    }
}
