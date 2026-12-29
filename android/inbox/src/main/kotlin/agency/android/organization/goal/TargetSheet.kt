package agency.android.organization.goal

import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.organization.ChartKpi
import agency.android.client.organization.KpiUnit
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

/** The unit a KPI's value is written in beside the field, as the definition gives it: none for a KPI that gives none (never a guessed one), and none for seconds, which are written as a duration. */
internal fun valueUnit(kpi: ChartKpi): String? = when (kpi.unit) {
    KpiUnit.MONEY -> kpi.currency?.let(::shownLabel)
    KpiUnit.PERCENT -> "%"
    KpiUnit.RATIO -> "×"
    KpiUnit.SECONDS, KpiUnit.COUNT, KpiUnit.UNKNOWN -> null
}

/** The text the field opens with for a value the target has: the card's own writing for a KPI in seconds (`2d`), and the definition's number for any other. */
internal fun ownValueText(kpi: ChartKpi, value: String, format: GoalFormat): String = if (kpi.unit == KpiUnit.SECONDS) format.value(kpi, value) else value

/**
 * The value a field's text stands for, in the definition's one form: for a KPI in seconds the duration it reads as (none when it reads as none), and an untouched
 * text, which the card rounded, stands for the exact seconds the target has. For any other KPI the text is the value itself.
 */
internal fun valueSent(kpi: ChartKpi?, text: String, ownValue: String?, ownText: String, words: OrganizationWords): String? = when {
    kpi?.unit != KpiUnit.SECONDS -> text
    ownValue != null && text == ownText -> ownValue
    else -> durationSeconds(text, words)
}

/** What is wrong with a draft of the value of a KPI: for one in seconds, that its text is no duration; for any other, its form. Nothing is said before something is written. */
internal fun valueProblemOf(kpi: ChartKpi?, text: String, sent: String?): String? = when {
    text.isEmpty() -> null
    kpi?.unit == KpiUnit.SECONDS -> if (sent == null) "goal.edit.valueDuration" else null
    else -> valueProblem(text)
}

/** The request a draft makes: none until the KPI is chosen, the value is in its one form and the day is a calendar day, and none for an own target that is not changed. */
internal fun draftRequest(mode: SheetMode, kpi: String?, value: String, day: String): TargetRequest.Set? {
    if (kpi == null || !isTargetValue(value) || !isTargetDay(day)) return null
    val isUnchanged = mode is SheetMode.Own && mode.own.value == value && mode.own.by == day
    return if (isUnchanged) null else TargetRequest.Set(kpi, value, day)
}

/** What a request that did not end in a change or a held one says, in the words of the plugins' writes: the screen's sentence and then what the node answered. */
internal fun targetOutcomeText(outcome: OrgChangeWrite?, words: OrganizationWords): String? =
    changeOutcomeText(outcome, words.text("goal.edit.notChanged"), words)

/** The same for any org change of the tab, whose own sentence for "nothing changed" is [notChanged]. */
internal fun changeOutcomeText(outcome: OrgChangeWrite?, notChanged: String, words: OrganizationWords): String? {
    val said = when (outcome) {
        null, is OrgChangeWrite.Held, is OrgChangeWrite.Changed -> return null
        is OrgChangeWrite.Refused -> PluginOutcome.Refused(outcome.status, outcome.reason)
        is OrgChangeWrite.Failed -> PluginOutcome.Failed(outcome.reason)
        OrgChangeWrite.NotKnown -> PluginOutcome.NotKnown
    }
    return outcomeText(said, notChanged, words)
}

/**
 * The owner's sheet for one unit's target: the KPI (chosen, or the one of the own target), the value, the deadline, and the request. Nothing is changed until the root key signs it.
 * It is drawn on the tab, under its heading, and not in a window of its own: the page stays where it was, and back closes it. [initialText] is the text the field opens with in place of the target's own,
 * which is how a preview draws a text that was typed.
 */
@Composable
internal fun TargetSheet(
    unitLabel: String, mode: SheetMode, controls: TargetControls, words: OrganizationWords, format: GoalFormat, initialText: String? = null, onClose: () -> Unit,
) {
    val own = (mode as? SheetMode.Own)?.own
    var kpiId by remember { mutableStateOf(if (mode is SheetMode.Own) mode.kpi.id else (mode as SheetMode.New).choices.firstOrNull()?.id) }
    val ownText = (mode as? SheetMode.Own)?.let { ownValueText(it.kpi, it.own.value, format) }.orEmpty()
    var value by remember { mutableStateOf(initialText ?: ownText) }
    var day by remember { mutableStateOf(own?.by.orEmpty()) }
    var isDayTouched by remember { mutableStateOf(false) }
    val kpi = when (mode) { is SheetMode.Own -> mode.kpi; is SheetMode.New -> mode.choices.find { it.id == kpiId } }
    val sent = valueSent(kpi, value, own?.value, ownText, words)
    val problem = valueProblemOf(kpi, value, sent)
    val request = draftRequest(mode, kpi?.id, sent.orEmpty(), day)
    val outcome = controls.outcome
    val isRefused = outcome is OrgChangeWrite.Refused && (outcome.status == 403 || outcome.status == 404)
    val isLocked = controls.isWorking || isRefused
    LaunchedEffect(outcome) { if (outcome is OrgChangeWrite.Held || outcome is OrgChangeWrite.Changed) { controls.clear(); onClose() } }
    val close = { if (!controls.isWorking) { controls.clear(); onClose() } }
    BackHandler(onBack = close)
    OutlinedCard(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(16.dp).testTag("target-sheet"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(words.text("goal.edit.sheetTitle", "unit" to unitLabel), style = MaterialTheme.typography.titleMedium, modifier = Modifier.semantics { heading() })
            when (mode) {
                is SheetMode.Own -> Text(shownLabel(mode.kpi.label), style = MaterialTheme.typography.titleSmall)
                is SheetMode.New -> KpiChoice(mode.choices, kpiId, !isLocked, words) { kpiId = it }
            }
            // A duration has spaces inside it (`1h 30m`), which a trim at each key would take away as they are typed; its reader trims the ends.
            ValueField(value, kpi, problem, !isLocked, words) { value = if (kpi?.unit == KpiUnit.SECONDS) it else it.trim() }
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
        suffix = kpi?.let(::valueUnit)?.let { unit -> { Text(unit) } },
        supportingText = (problem ?: if (kpi?.unit == KpiUnit.SECONDS) "goal.edit.durationHint" else null)?.let { key -> { Text(words.text(key)) } },
        // mutants: skip next line: the keyboard type is not in the semantics tree or any state a unit test can read
        keyboardOptions = KeyboardOptions(keyboardType = if (kpi?.unit == KpiUnit.SECONDS) KeyboardType.Text else KeyboardType.Decimal))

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
