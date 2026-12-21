package agency.android.settings

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier

/**
 * The settings: a list of rows in groups, and the one row that is open. A row is a [SettingsRow] and one line where the host lists it;
 * nothing else of the screen names it. The row that is open is found among the rows given now, so a row that is gone is not drawn open. A host that wants a row open asks for it by
 * its id in [openRow] and is told in [onAskAnswered] once the screen has answered it: the row is open, or, when it is not among the rows, nothing is and the ask is dropped.
 */
@Composable
fun SettingsScreen(
    sections: List<SettingsSection>, words: SettingsWords, enabled: Boolean, modifier: Modifier = Modifier,
    openRow: String? = null, onAskAnswered: () -> Unit = {},
) {
    var opened by rememberSaveable { mutableStateOf<String?>(null) }
    val isAskedRowThere = openRow != null && sections.any { section -> section.rows.any { it.id == openRow } }
    LaunchedEffect(openRow) { if (openRow != null) { if (isAskedRowThere) opened = openRow; onAskAnswered() } }
    val row = opened?.let { id -> sections.firstNotNullOfOrNull { section -> section.rows.firstOrNull { it.id == id } } }
    // Decided by what was drawn, not by the state as it is when the effect runs: an ask taken in the same frame must not be reset by a drawing that did not know it.
    val isOpenRowGone = opened != null && row == null
    LaunchedEffect(isOpenRowGone) { if (isOpenRowGone) opened = null }
    BackHandler(enabled = row != null) { opened = null }
    if (row != null) SettingsDetail(row, words, onBack = { opened = null }, modifier)
    else SettingsList(sections, words, enabled, onOpen = { opened = it }, modifier)
}
