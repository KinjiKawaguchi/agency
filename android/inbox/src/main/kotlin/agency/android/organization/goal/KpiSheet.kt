package agency.android.organization.goal

import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.organization.kpis.KPI_LABEL_MAX
import agency.android.client.organization.kpis.NewKpi
import agency.android.client.organization.kpis.NewKpiUnit
import agency.android.client.organization.kpis.isKpiLabel
import agency.android.client.text.shownLabel
import agency.android.organization.OrganizationWords
import agency.android.organization.budget.Notice
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

/**
 * The owner's way to add the org's first KPI: a line for each one that waits for the root key, and the button that opens the sheet. [isOpen] is how a preview draws the sheet.
 */
@Composable
internal fun AddKpi(controls: KpiAddControls, words: OrganizationWords, isOpen: Boolean = false) {
    var isAdding by remember { mutableStateOf(isOpen) }
    controls.held.forEach { kpi ->
        Notice(Modifier.testTag("kpi-held").semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }) {
            Text(words.text("goal.kpi.waiting", "label" to shownLabel(kpi.label)))
            Text(words.text("goal.edit.inInbox"))
        }
    }
    if (isAdding) KpiSheet(controls, words) { isAdding = false }
    else OutlinedButton({ isAdding = true }, Modifier.testTag("kpi-add")) { Text(words.text("goal.kpi.add")) }
}

/** The sheet for a new KPI: its name, what it is measured in and which way is better. Nothing is added until the root key signs it. */
@Composable
private fun KpiSheet(controls: KpiAddControls, words: OrganizationWords, onClose: () -> Unit) {
    var name by remember { mutableStateOf("") }
    var unit by remember { mutableStateOf(NewKpiUnit.PERCENT) }
    var isHigherBetter by remember { mutableStateOf(true) }
    val outcome = controls.outcome
    val isRefused = outcome is OrgChangeWrite.Refused && (outcome.status == 403 || outcome.status == 404)
    val isLocked = controls.isWorking || isRefused
    LaunchedEffect(outcome) { if (outcome is OrgChangeWrite.Held || outcome is OrgChangeWrite.Changed) { controls.clear(); onClose() } }
    val close = { if (!controls.isWorking) { controls.clear(); onClose() } }
    BackHandler(onBack = close)
    OutlinedCard(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(16.dp).testTag("kpi-sheet"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(words.text("goal.kpi.sheetTitle"), style = MaterialTheme.typography.titleMedium, modifier = Modifier.semantics { heading() })
            OutlinedTextField(name, { if (it.codePointCount(0, it.length) <= KPI_LABEL_MAX) name = it }, Modifier.fillMaxWidth().testTag("kpi-name"),
                enabled = !isLocked, singleLine = true, label = { Text(words.text("goal.kpi.name")) })
            Choice(words.text("goal.kpi.unit"), NewKpiUnit.entries.map { it to words.text("goal.kpi.units.${it.name.lowercase(java.util.Locale.ROOT)}") },
                unit, !isLocked, "kpi-unit") { unit = it }
            Choice(words.text("goal.kpi.direction"), listOf(true to words.text("goal.kpi.higher"), false to words.text("goal.kpi.lower")),
                isHigherBetter, !isLocked, "kpi-higher") { isHigherBetter = it }
            changeOutcomeText(outcome, words.text("goal.kpi.notAdded"), words)?.let { Text(it, Modifier.testTag("kpi-outcome"), color = MaterialTheme.colorScheme.error) }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                TextButton(close, enabled = !controls.isWorking) { Text(words.text("goal.edit.cancelChange")) }
                TextButton({ controls.send(NewKpi(name.trim(), unit, isHigherBetter)) }, Modifier.testTag("kpi-send"),
                    enabled = isKpiLabel(name.trim()) && !isLocked) { Text(words.text("goal.edit.requestChange")) }
            }
        }
    }
}

/** One of a few, as a list of radio buttons under its name. */
@Composable
private fun <T> Choice(title: String, options: List<Pair<T, String>>, chosen: T, isEnabled: Boolean, tag: String, onChoose: (T) -> Unit) {
    Text(title, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
    options.forEach { (value, text) ->
        Row(Modifier.fillMaxWidth().selectable(chosen == value, enabled = isEnabled, role = Role.RadioButton) { onChoose(value) }
            .testTag("$tag-${value.toString().lowercase(java.util.Locale.ROOT)}"),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            RadioButton(chosen == value, null, enabled = isEnabled)
            Text(text)
        }
    }
}
