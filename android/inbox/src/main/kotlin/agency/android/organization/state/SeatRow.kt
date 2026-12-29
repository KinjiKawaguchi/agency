package agency.android.organization.state

import agency.android.client.organization.ChartSeat
import agency.android.client.text.shownLabel
import agency.android.organization.OrganizationWords
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.dp

/** A seat no one has taken: a dashed circle where a face would be, and the name. It opens nothing; that no one has joined it is said on a long press and to a screen reader. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun SeatRow(seat: ChartSeat, words: OrganizationWords) {
    val name = shownLabel(seat.label)
    TooltipBox(positionProvider = TooltipDefaults.rememberTooltipPositionProvider(TooltipAnchorPosition.Above), tooltip = { PlainTooltip { Text(words.text("notJoined")) } },
        state = rememberTooltipState()) {
        Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).clearAndSetSemantics { contentDescription = words.text("seatLabel", "name" to name) },
            horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            SeatCircle()
            Text(name, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
private fun SeatCircle() {
    // The web's third ink: the second, a little lighter. The theme's outline is the colour of a hairline, too faint for dashes.
    val color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.8f)
    Canvas(Modifier.size(20.dp)) {
        val line = 1.dp.toPx()
        drawCircle(color, radius = (size.minDimension - line) / 2, center = Offset(size.width / 2, size.height / 2),
            style = Stroke(line, pathEffect = PathEffect.dashPathEffect(floatArrayOf(3.dp.toPx(), 2.dp.toPx()))))
    }
}
