package agency.android.organization.budget

import agency.android.inbox.LocalInboxWarningColor
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.*
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp

/** A line inside a gauge that means something (a budget): where it is, its name above it, and whether the fill past it warns. */
internal data class GaugeLimit(val at: Double, val label: String, val caution: Boolean)

/** Where a value sits in a frame from 0 to `end`, from 0 to 1: nothing for a frame of no size, and never past either end. */
internal fun shareOf(value: Double, end: Double): Float =
    if (!value.isFinite() || !end.isFinite() || end <= 0.0) 0f else (value / end).coerceIn(0.0, 1.0).toFloat()

/**
 * The web's `Gauge`: a framed track from 0 to a named end with a tick at each quarter, the fill inside it, and a line,
 * named above it, where a limit is. A value past the end fills the frame and no more. A limit at the right end names
 * that end above it, so the end word under it is left out. Gauges in rows that share one frame leave out their end words.
 */
@Composable
internal fun BudgetGauge(label: String, value: Double, end: Double, startLabel: String? = null, endLabel: String? = null,
    limit: GaugeLimit? = null, modifier: Modifier = Modifier) {
    val filled = shareOf(value, end)
    val boundary = limit?.let { shareOf(it.at, end) }
    val fill = MaterialTheme.colorScheme.onSurface
    val frame = MaterialTheme.colorScheme.outline
    val warning = LocalInboxWarningColor.current
    Column(modifier.fillMaxWidth().testTag("budget-gauge"), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        if (limit != null && boundary != null) Text(limit.label, Modifier.fillMaxWidth(), style = MaterialTheme.typography.labelSmall,
            color = if (limit.caution) warning else MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = when { boundary < 0.3f -> TextAlign.Start; boundary > 0.7f -> TextAlign.End; else -> TextAlign.Center })
        Canvas(Modifier.fillMaxWidth().height(12.dp).semantics {
            contentDescription = label
            progressBarRangeInfo = ProgressBarRangeInfo(filled, 0f..1f)
        }) {
            val stroke = 1.dp.toPx()
            drawRect(fill, size = Size(size.width * filled, size.height))
            if (limit?.caution == true && boundary != null && filled > boundary) {
                drawRect(warning, Offset(size.width * boundary, 0f), Size(size.width * (filled - boundary), size.height))
            }
            for (quarter in 1..3) {
                val x = size.width * quarter / 4f
                drawLine(frame, Offset(x, size.height * 0.6f), Offset(x, size.height), stroke)
            }
            drawRect(frame, style = Stroke(stroke))
            if (boundary != null) drawLine(if (limit.caution) warning else fill, Offset(size.width * boundary, -4.dp.toPx()),
                Offset(size.width * boundary, size.height + 4.dp.toPx()), 2.dp.toPx())
        }
        val isLimitAtEnd = boundary != null && boundary >= 1f
        if (startLabel != null && endLabel != null) GaugeScale(startLabel, endLabel.takeUnless { isLimitAtEnd })
    }
}

/** The words under a gauge's ends; the right one only where nothing above names that end. */
@Composable
internal fun GaugeScale(start: String, end: String?) = Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
    Text(start, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    if (end != null) Text(end, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
}
