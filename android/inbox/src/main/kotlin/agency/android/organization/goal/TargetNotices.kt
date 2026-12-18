package agency.android.organization.goal

import agency.android.client.organization.ChartKpi
import agency.android.client.organization.ChartTarget
import agency.android.client.organization.targets.HeldTargetChange
import agency.android.client.text.shownLabel
import agency.android.organization.OrganizationWords
import agency.android.organization.budget.Notice
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics

/** The sentence of one change that waits: what it asks, then what the target stays until it is signed (the signed target the chart shows, or none). The asked target is never drawn as made. */
internal fun heldSentence(change: HeldTargetChange, kpi: ChartKpi?, signed: ChartTarget?, words: OrganizationWords, format: GoalFormat, isJapanese: Boolean): String {
    val label = kpi?.let { shownLabel(it.label) } ?: change.kpi
    fun shown(value: String) = kpi?.let { format.value(it, value) } ?: value
    val value = change.value
    val by = change.by
    val asks = when {
        change.isClear -> words.text("goal.edit.waitingRemoving", "kpi" to label)
        value == null || by == null -> words.text("goal.edit.waitingUnknown")
        else -> words.text("goal.edit.waitingSetting", "kpi" to label, "value" to shown(value), "date" to format.day(by))
    }
    val stays = signed?.let { words.text("goal.edit.stays", "value" to shown(it.value)) } ?: words.text("goal.edit.staysUnset")
    return asks + (if (isJapanese) "" else " ") + stays
}

/** One line for each change of this unit's targets that waits for the root key, and where it is signed. */
@Composable
internal fun TargetNotices(held: List<HeldTargetChange>, kpiOf: (String) -> ChartKpi?, own: List<ChartTarget>, words: OrganizationWords, format: GoalFormat, isJapanese: Boolean) {
    held.forEach { change ->
        Notice(Modifier.testTag("target-held-${change.kpi}").semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }) {
            Text(heldSentence(change, kpiOf(change.kpi), own.find { it.kpi == change.kpi }, words, format, isJapanese))
            Text(words.text("goal.edit.inInbox"))
        }
    }
}
