package agency.android.organization.budget

import agency.android.inbox.LocalInboxWarningColor
import agency.android.organization.OrganizationWords
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.text.NumberFormat
import java.math.RoundingMode
import androidx.compose.ui.layout.Layout
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale
import kotlin.math.floor

internal class BudgetFormat(val locale: Locale) {
    fun money(value: Number) = "$" + NumberFormat.getNumberInstance(locale).apply { maximumFractionDigits = 3; roundingMode = RoundingMode.HALF_UP }.format(value)
    fun percent(value: Double) = floor(value + .5).toLong().toString() + "%"
    fun date(value: String) = runCatching { LocalDate.parse(value).format(DateTimeFormatter.ofLocalizedDate(FormatStyle.SHORT).withLocale(locale)) }.getOrDefault(value)
}

@Composable
internal fun budgetWords() = OrganizationWords.forLanguage(LocalConfiguration.current.locales[0].language)
@Composable
internal fun budgetFormat() = BudgetFormat(LocalConfiguration.current.locales[0])
@Composable
internal fun BudgetHeading(text: String) = Text(text, style = MaterialTheme.typography.titleMedium, modifier = Modifier.semantics { heading() })
@Composable
internal fun BudgetMuted(text: String) = Text(text, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

/** A warning is a left line, with no filled box, as on the approved budget screen. */
@Composable
internal fun BudgetNotice(title: String?, body: String) {
    val warning = LocalInboxWarningColor.current
    Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Canvas(Modifier.width(3.dp).fillMaxHeight()) { drawRect(warning) }
        Column(Modifier.weight(1f).padding(vertical = 6.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            if (title != null) Text(title, fontWeight = FontWeight.SemiBold)
            Text(body)
        }
    }
}

/** All row bars use the same end; the line marks the node's cap or home threshold. */
@Composable
internal fun BudgetGauge(value: Double, end: Double, label: String, edge: String? = null,
    limit: Double? = null, limitLabel: String? = null, caution: Boolean = false, start: String = "$0") {
    val ink = MaterialTheme.colorScheme.onSurface
    val track = MaterialTheme.colorScheme.outlineVariant
    val warning = LocalInboxWarningColor.current
    val fraction = if (end > 0) (value / end).coerceIn(0.0, 1.0).toFloat() else 0f
    val mark = limit?.let { if (end > 0) (it / end).coerceIn(0.0, 1.0).toFloat() else 0f }
    Column(Modifier.fillMaxWidth().semantics { contentDescription = label; progressBarRangeInfo = ProgressBarRangeInfo(fraction, 0f..1f) }, verticalArrangement = Arrangement.spacedBy(5.dp)) {
        if (limitLabel != null) BudgetLimitLabel(limitLabel, mark ?: 0f, caution)
        Canvas(Modifier.fillMaxWidth().height(8.dp)) {
            drawRect(track)
            drawRect(ink, size = Size(size.width * fraction, size.height))
            if (caution && mark != null && fraction > mark) drawRect(warning, Offset(size.width * mark, 0f), Size(size.width * (fraction - mark), size.height))
            for (tick in listOf(.25f, .5f, .75f)) drawLine(track, Offset(size.width * tick, 0f), Offset(size.width * tick, size.height), 1.dp.toPx())
            if (mark != null) drawLine(if (caution) warning else ink, Offset(size.width * mark, -2.dp.toPx()), Offset(size.width * mark, size.height + 2.dp.toPx()), 2.dp.toPx())
        }
        if (edge != null) Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) { BudgetMuted(start); BudgetMuted(edge) }
    }
}

@Composable
private fun BudgetLimitLabel(text: String, position: Float, caution: Boolean) {
    val color = if (caution) LocalInboxWarningColor.current else MaterialTheme.colorScheme.onSurfaceVariant
    Layout(content = { Text(text, style = MaterialTheme.typography.bodySmall, color = color) }, modifier = Modifier.fillMaxWidth()) { children, constraints ->
        val label = children.single().measure(constraints.copy(minWidth = 0))
        val anchor = if (position < .3f) 0f else if (position > .7f) 1f else .5f
        val x = (constraints.maxWidth * position - label.width * anchor).toInt().coerceIn(0, maxOf(0, constraints.maxWidth - label.width))
        layout(constraints.maxWidth, label.height) { label.placeRelative(x, 0) }
    }
}
