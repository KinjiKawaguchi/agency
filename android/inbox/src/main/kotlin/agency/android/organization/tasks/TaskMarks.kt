package agency.android.organization.tasks

import agency.android.organization.OrganizationWords
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.*
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

/** The web task tab's 16-unit drawings, with the same words for assistive reading. */
@Composable
internal fun TaskMark(state: String, words: OrganizationWords) {
    val ink = MaterialTheme.colorScheme.onSurfaceVariant
    val paper = MaterialTheme.colorScheme.surface
    Canvas(Modifier.size(16.dp).semantics { contentDescription = words.text("tasks.states.$state") }) {
        scale(size.width / 16, size.height / 16, pivot = Offset.Zero) {
            drawCircle(ink, 6f, Offset(8f, 8f), style = if (state == "done") Fill else
                Stroke(1.5f, pathEffect = if (state == "backlog") PathEffect.dashPathEffect(floatArrayOf(2.2f, 2.2f)) else null))
            when (state) {
                "inProgress" -> drawArc(ink, -90f, 180f, true, Offset(2f, 2f), Size(12f, 12f))
                "release" -> {
                    drawLine(ink, Offset(8f, 11f), Offset(8f, 5.5f), 1.5f, StrokeCap.Round)
                    drawPath(Path().apply { moveTo(5.5f, 8f); lineTo(8f, 5.5f); lineTo(10.5f, 8f) }, ink, style = Stroke(1.5f, cap = StrokeCap.Round, join = StrokeJoin.Round))
                }
                "done" -> drawPath(Path().apply { moveTo(5.3f, 8.2f); lineTo(7.1f, 10f); lineTo(10.7f, 6.2f) }, paper, style = Stroke(1.5f, cap = StrokeCap.Round, join = StrokeJoin.Round))
                "unknown" -> {
                    drawPath(Path().apply { moveTo(6.4f, 6.3f); cubicTo(6.4f, 3.8f, 11f, 4.3f, 8.8f, 7.8f); cubicTo(8.3f, 8.1f, 8f, 8.4f, 8f, 9f) }, ink, style = Stroke(1.5f, cap = StrokeCap.Round))
                    drawLine(ink, Offset(8f, 11.4f), Offset(8f, 11.5f), 1.5f, StrokeCap.Round)
                }
            }
        }
    }
}
@Composable
internal fun TaskPriority(value: String?, words: OrganizationWords) {
    val word = value?.takeUnless { it == "unknown" } ?: "none"
    val level = when (word) { "highest" -> 4; "high" -> 3; "medium" -> 2; "low" -> 1; else -> 0 }
    val ink = MaterialTheme.colorScheme.onSurfaceVariant
    val paper = MaterialTheme.colorScheme.surface
    Canvas(Modifier.size(16.dp).semantics { contentDescription = words.text("tasks.priorityOf", "name" to words.text("tasks.priorities.$word")) }) {
        scale(size.width / 16, size.height / 16, pivot = Offset.Zero) {
            if (level == 4) {
                drawRoundRect(ink, Offset(1.5f, 1.5f), Size(13f, 13f), CornerRadius(2f))
                drawLine(paper, Offset(8f, 4.2f), Offset(8f, 9.2f), 1.8f, StrokeCap.Round)
                drawCircle(paper, 1f, Offset(8f, 11.7f))
            } else repeat(3) { bar ->
                drawRoundRect(ink.copy(alpha = if (bar < level) 1f else .25f),
                    Offset(2 + bar * 4.5f, 10 - bar * 3.5f), Size(3f, 4 + bar * 3.5f), CornerRadius(.6f))
            }
        }
    }
}
