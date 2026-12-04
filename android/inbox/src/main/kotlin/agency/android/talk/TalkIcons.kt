package agency.android.talk

import agency.android.inbox.R
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

@Composable
internal fun TalkIcon(id: Int, label: String? = null, modifier: Modifier = Modifier) {
    Icon(painterResource(id), label, modifier.size(20.dp))
}

@Composable
internal fun TalkIconButton(id: Int, label: String, enabled: Boolean = true, onClick: () -> Unit) {
    IconButton(onClick, Modifier.size(44.dp), enabled = enabled) { TalkIcon(id, label) }
}

@Composable
internal fun AgentMark(state: String?, words: TalkWords) {
    val label = state?.takeIf { it in setOf("working", "idle", "away") }?.let { words.text("states.$it") }
    val ink = MaterialTheme.colorScheme.onSurfaceVariant
    val panel = MaterialTheme.colorScheme.surface
    val working = if (panel.luminance() < .5f) Color(0xFF3CCF82) else Color(0xFF148A4F)
    Box(Modifier.size(32.dp).semantics { if (label != null) contentDescription = label }) {
        Icon(painterResource(R.drawable.talk_agent), null,
            Modifier.size(28.dp).alpha(if (state == "away") .5f else 1f))
        if (label != null) Canvas(Modifier.size(12.dp).align(Alignment.BottomEnd)) {
            drawCircle(panel)
            val radius = size.minDimension / 2 - 1.5.dp.toPx()
            val stroke = Stroke(1.dp.toPx(), pathEffect = if (state == "away")
                PathEffect.dashPathEffect(floatArrayOf(2.2.dp.toPx(), 1.8.dp.toPx())) else null)
            if (state == "working") drawCircle(working, radius)
            else drawCircle(ink, radius, style = stroke)
        }
    }
}

@Composable
internal fun TalkCount(id: Int, count: Long, label: String) {
    Row(Modifier.clearAndSetSemantics { contentDescription = label },
        horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
        TalkIcon(id)
        Text(count.toString(), style = MaterialTheme.typography.labelMedium)
    }
}
