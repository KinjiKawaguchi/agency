package agency.android.organization.goal

import agency.android.client.organization.ChartKpi
import agency.android.client.organization.KpiUnit
import agency.android.client.organization.targets.TargetWrite
import agency.android.client.organization.targets.isTargetDay
import agency.android.client.organization.targets.isTargetValue
import agency.android.client.text.shownLabel
import agency.android.organization.OrganizationWords
import agency.android.organization.plugins.PluginOutcome
import agency.android.organization.plugins.outcomeText
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp

/** What is wrong with a draft of the value: nothing, a figure that ends in a zero after the dot (which has its own hint), or any other form. */
internal fun valueProblem(draft: String): String? = when {
    isTargetValue(draft) -> null
    Regex("-?[0-9]+\\.[0-9]*0").matches(draft) -> "goal.edit.valueTrailingZero"
    else -> "goal.edit.valueForm"
}

/** The unit a KPI's value is written in beside the field, as the definition gives it: none for a KPI that gives none (never a guessed one). */
internal fun valueUnit(kpi: ChartKpi, words: OrganizationWords): String? = when (kpi.unit) {
    KpiUnit.MONEY -> kpi.currency?.let(::shownLabel)
    KpiUnit.SECONDS -> words.text("goal.edit.seconds")
    KpiUnit.PERCENT -> "%"
    KpiUnit.RATIO -> "×"
    KpiUnit.COUNT, KpiUnit.UNKNOWN -> null
}

/** The request a draft makes: none until the KPI is chosen, the value is in its one form and the day is a calendar day, and none for an own target that is not changed. */
internal fun draftRequest(mode: SheetMode, kpi: String?, value: String, day: String): TargetRequest.Set? {
    if (kpi == null || !isTargetValue(value) || !isTargetDay(day)) return null
    val isUnchanged = mode is SheetMode.Own && mode.own.value == value && mode.own.by == day
    return if (isUnchanged) null else TargetRequest.Set(kpi, value, day)
}

/** What a request that did not end in a change or a held one says, in the words of the plugins' writes: the screen's sentence and then what the node answered. */
internal fun targetOutcomeText(outcome: TargetWrite?, words: OrganizationWords): String? {
    val said = when (outcome) {
        null, is TargetWrite.Held, is TargetWrite.Changed -> return null
        is TargetWrite.Refused -> PluginOutcome.Refused(outcome.status, outcome.reason)
        is TargetWrite.Failed -> PluginOutcome.Failed(outcome.reason)
        TargetWrite.NotKnown -> PluginOutcome.NotKnown
    }
    return outcomeText(said, words.text("goal.edit.notChanged"), words)
}

/**
 * The owner's sheet for one unit's target: the KPI (chosen, or the one of the own target), the value, the deadline, and the request. Nothing is changed until the root key signs it.
 * It is drawn on the tab, under its heading, and not in a window of its own: the page stays where it was, and back closes it.
 */
@Composable
internal fun TargetSheet(unitLabel: String, mode: SheetMode, controls: TargetControls, words: OrganizationWords, onClose: () -> Unit) {
    val own = (mode as? SheetMode.Own)?.own
    var kpiId by remember { mutableStateOf(if (mode is SheetMode.Own) mode.kpi.id else (mode as SheetMode.New).choices.firstOrNull()?.id) }
    var value by remember { mutableStateOf(own?.value.orEmpty()) }
    var day by remember { mutableStateOf(own?.by.orEmpty()) }
    var isDayTouched by remember { mutableStateOf(false) }
    val kpi = when (mode) { is SheetMode.Own -> mode.kpi; is SheetMode.New -> mode.choices.find { it.id == kpiId } }
    val problem = if (value.isEmpty()) null else valueProblem(value)
    val request = draftRequest(mode, kpi?.id, value, day)
    val outcome = controls.outcome
    val isRefused = outcome is TargetWrite.Refused && (outcome.status == 403 || outcome.status == 404)
    val isLocked = controls.isWorking || isRefused
    LaunchedEffect(outcome) { if (outcome is TargetWrite.Held || outcome is TargetWrite.Changed) { controls.clear(); onClose() } }
    val close = { if (!controls.isWorking) { controls.clear(); onClose() } }
    BackHandler(onBack = close)
    OutlinedCard(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(16.dp).testTag("target-sheet"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(words.text("goal.edit.sheetTitle", "unit" to unitLabel), style = MaterialTheme.typography.titleMedium, modifier = Modifier.semantics { heading() })
            when (mode) {
                is SheetMode.Own -> Text(shownLabel(mode.kpi.label), style = MaterialTheme.typography.titleSmall)
                is SheetMode.New -> KpiChoice(mode.choices, kpiId, !isLocked, words) { kpiId = it }
            }
            ValueField(value, kpi, problem, !isLocked, words) { value = it.trim() }
            DayField(day, isDayTouched && !isTargetDay(day), !isLocked, words) { day = it.trim(); isDayTouched = true }
            targetOutcomeText(outcome, words)?.let { Text(it, Modifier.testTag("target-outcome"), color = MaterialTheme.colorScheme.error) }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End), verticalAlignment = Alignment.CenterVertically) {
                if (mode is SheetMode.Own) {
                    TextButton({ controls.send(TargetRequest.Clear(mode.kpi.id)) }, Modifier.testTag("target-remove"), enabled = !isLocked) {
                        Text(words.text("goal.edit.removeTarget"))
                    }
                    Spacer(Modifier.weight(1f))
                }
                TextButton(close, enabled = !controls.isWorking) { Text(words.text("goal.edit.cancelChange")) }
                TextButton({ request?.let(controls::send) }, Modifier.testTag("target-send"), enabled = request != null && !isLocked) {
                    Text(words.text("goal.edit.requestChange"))
                }
            }
        }
    }
}

@Composable
private fun ValueField(value: String, kpi: ChartKpi?, problem: String?, isEnabled: Boolean, words: OrganizationWords, onChange: (String) -> Unit) =
    OutlinedTextField(value, onChange, Modifier.fillMaxWidth().testTag("target-value"), enabled = isEnabled, singleLine = true,
        label = { Text(words.text("goal.edit.valueInput")) }, isError = problem != null,
        suffix = kpi?.let { valueUnit(it, words) }?.let { unit -> { Text(unit) } },
        supportingText = problem?.let { key -> { Text(words.text(key)) } },
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal))

@Composable
private fun DayField(day: String, isWrong: Boolean, isEnabled: Boolean, words: OrganizationWords, onChange: (String) -> Unit) =
    OutlinedTextField(day, onChange, Modifier.fillMaxWidth().testTag("target-day"), enabled = isEnabled, singleLine = true,
        label = { Text(words.text("goal.edit.dayInput")) }, placeholder = { Text("YYYY-MM-DD") }, isError = isWrong,
        supportingText = if (isWrong) { { Text(words.text("goal.edit.dayInvalid")) } } else null,
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number))

@Composable
private fun KpiChoice(choices: List<ChartKpi>, chosen: String?, isEnabled: Boolean, words: OrganizationWords, onChoose: (String) -> Unit) {
    Text(words.text("goal.edit.kpiInput"), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
    choices.forEach { kpi ->
        Row(Modifier.fillMaxWidth().selectable(chosen == kpi.id, enabled = isEnabled, role = Role.RadioButton) { onChoose(kpi.id) }.testTag("target-kpi-${kpi.id}"),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            RadioButton(chosen == kpi.id, null, enabled = isEnabled)
            Text(shownLabel(kpi.label))
        }
    }
}
