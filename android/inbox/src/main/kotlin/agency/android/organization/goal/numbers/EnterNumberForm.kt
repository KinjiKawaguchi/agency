package agency.android.organization.goal.numbers

import agency.android.client.organization.KpiUnit
import agency.android.client.organization.outcomes.NumberProblem
import agency.android.client.organization.outcomes.OutcomeKpi
import agency.android.client.organization.outcomes.enterableDays
import agency.android.organization.budget.Muted
import agency.android.organization.outcomes.OutcomeUi
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import java.time.LocalDate

/**
 * Where the owner enters a number of a KPI for a day, in the web's order: the number, the day (the node's today unless changed, picked with the system's date picker, which offers only the
 * days the node takes), then save and close. What was typed lives here and nowhere else: it is not kept when the form is left, and it is cleared once the node has saved it. The node decides;
 * the check before the write only says a mistake early.
 */
@Composable
internal fun EnterNumberForm(controls: NumberControls, kpi: OutcomeKpi, today: LocalDate, ui: OutcomeUi, onClose: () -> Unit) {
    val actions = controls.actions
    var value by remember { mutableStateOf("") }
    var day by remember { mutableStateOf(today) }
    var isPicking by remember { mutableStateOf(false) }
    val result = actions.result?.takeIf { it.kpi == kpi.id }?.outcome
    LaunchedEffect(result) { if (result is EntryOutcome.Saved) value = "" }
    val save = { if (!actions.isWorking) actions.save(kpi.id, day, entryValueText(kpi, value, ui.words), today) }
    EnterNumberFields(kpi, value, day, result, actions.isWorking, ui, { value = it; actions.clear(kpi.id) }, { isPicking = true }, save) { actions.clear(kpi.id); onClose() }
    if (isPicking) DayPicker(day, enterableDays(today), ui, { day = it; actions.clear(kpi.id); isPicking = false }) { isPicking = false }
}

/** The form's fields and buttons for what was typed and what the last entry came to: all its state is the caller's, so that a preview can draw any of it. */
@Composable
internal fun EnterNumberFields(
    kpi: OutcomeKpi, value: String, day: LocalDate, result: EntryOutcome?, isWorking: Boolean, ui: OutcomeUi,
    onValue: (String) -> Unit, onPickDay: () -> Unit, onSave: () -> Unit, onClose: () -> Unit,
) {
    Column(Modifier.fillMaxWidth().testTag("enter-${kpi.id}"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        OutlinedTextField(value, onValue, Modifier.fillMaxWidth().testTag("enter-value-${kpi.id}"), singleLine = true,
            label = { Text(ui.words.text("outcomes.enter.value")) }, isError = (result as? EntryOutcome.Problem)?.problem == NumberProblem.VALUE,
            supportingText = if (kpi.unit == KpiUnit.SECONDS) { { Text(ui.words.text("goal.edit.durationHint")) } } else null,
            // mutants: skip next line: the keyboard type is not in the semantics tree or any state a unit test can read
            keyboardOptions = KeyboardOptions(keyboardType = if (kpi.unit == KpiUnit.SECONDS) KeyboardType.Text else KeyboardType.Decimal, imeAction = ImeAction.Done), keyboardActions = KeyboardActions(onDone = { onSave() }))
        Muted(ui.words.text("outcomes.enter.day"))
        OutlinedButton(onPickDay, Modifier.fillMaxWidth().testTag("enter-day-${kpi.id}")) { Text(ui.format.day(day)) }
        result?.let { outcome ->
            val isMistake = outcome !is EntryOutcome.Saved
            Text(entryText(outcome, kpi, ui), Modifier.testTag("enter-result-${kpi.id}").semantics { liveRegion = LiveRegionMode.Polite },
                color = if (isMistake) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurface, style = MaterialTheme.typography.bodyMedium)
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End, verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
            TextButton(onClose, Modifier.testTag("enter-close-${kpi.id}")) { Text(ui.words.text("outcomes.enter.close")) }
            Button(onSave, Modifier.testTag("enter-save-${kpi.id}"), enabled = !isWorking) {
                Text(ui.words.text(if (isWorking) "outcomes.enter.saving" else "outcomes.enter.save"))
            }
        }
    }
}

/** The system's date picker, which offers only the days the node takes. A day chosen is the answer: there is no second button to confirm it. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DayPicker(day: LocalDate, days: ClosedRange<LocalDate>, ui: OutcomeUi, onPick: (LocalDate) -> Unit, onDismiss: () -> Unit) {
    val state = rememberDatePickerState(initialSelectedDateMillis = day.toUtcMillis(), selectableDates = object : SelectableDates {
        override fun isSelectableDate(utcTimeMillis: Long) = utcTimeMillis.toUtcDay() in days
        override fun isSelectableYear(year: Int) = year in days.start.year..days.endInclusive.year
    })
    val chosen = state.selectedDateMillis?.toUtcDay()
    LaunchedEffect(chosen) { if (chosen != null && chosen != day) onPick(chosen) }
    DatePickerDialog(onDismissRequest = onDismiss, confirmButton = {},
        dismissButton = { TextButton(onDismiss, Modifier.testTag("enter-day-close")) { Text(ui.words.text("outcomes.enter.close")) } }) { DatePicker(state) }
}

private fun LocalDate.toUtcMillis(): Long = atStartOfDay(java.time.ZoneOffset.UTC).toInstant().toEpochMilli()
private fun Long.toUtcDay(): LocalDate = java.time.Instant.ofEpochMilli(this).atZone(java.time.ZoneOffset.UTC).toLocalDate()
