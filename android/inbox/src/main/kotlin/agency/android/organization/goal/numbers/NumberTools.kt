package agency.android.organization.goal.numbers

import agency.android.client.organization.outcomes.OutcomeKpi
import agency.android.organization.outcomes.OutcomeUi
import androidx.compose.foundation.layout.*
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import java.time.LocalDate

/**
 * For the owner, whose numbers these are, under a KPI's card: the button that enters a number and the one that folds open the numbers entered. [today] is the node's day, the `until` of its
 * numbers. For anyone else neither is there, and this is not drawn.
 */
@Composable
internal fun NumberTools(controls: NumberControls, kpi: OutcomeKpi, today: LocalDate, ui: OutcomeUi) {
    var isEntering by remember(kpi.id) { mutableStateOf(false) }
    var isOpen by remember(kpi.id) { mutableStateOf(false) }
    Column(Modifier.fillMaxWidth().padding(top = 4.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            TextButton({ isOpen = !isOpen }, Modifier.testTag("history-toggle-${kpi.id}")) {
                Text(ui.words.text(if (isOpen) "outcomes.history.hide" else "outcomes.history.show"))
            }
            TextButton({ isEntering = true }, Modifier.testTag("enter-open-${kpi.id}"), enabled = !isEntering) { Text(ui.words.text("outcomes.enter.open")) }
        }
        if (isEntering) EnterNumberForm(controls, kpi, today, ui) { isEntering = false }
        if (isOpen) NumberHistory(controls, kpi, ui)
    }
}
