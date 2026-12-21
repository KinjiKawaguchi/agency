package agency.android.settings

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier

/**
 * The settings: a list of rows in groups, and the one row that is open. A row is a [SettingsRow] and one line where the host lists it;
 * nothing else of the screen names it. The row that is open is found among the rows given now, so a row that is gone is not drawn open. A host that wants a row open asks for it by
 * its id in [openRow] and is told in [onRowOpened] that the screen took the ask; an ask for a row that is not there is not taken.
 */
@Composable
fun SettingsScreen(
    sections: List<SettingsSection>, words: SettingsWords, enabled: Boolean, modifier: Modifier = Modifier,
    openRow: String? = null, onRowOpened: () -> Unit = {},
) {
    var opened by rememberSaveable { mutableStateOf<String?>(null) }
    // The ask waits until the row is among the rows: a row that reads its own state is not there at the first drawing.
    val askedRow = openRow?.takeIf { id -> sections.any { section -> section.rows.any { it.id == id } } }
    LaunchedEffect(askedRow) { if (askedRow != null) { opened = askedRow; onRowOpened() } }
    val row = opened?.let { id -> sections.firstNotNullOfOrNull { section -> section.rows.firstOrNull { it.id == id } } }
    // Decided by what was drawn, not by the state as it is when the effect runs: an ask taken in the same frame must not be reset by a drawing that did not know it.
    val isOpenRowGone = opened != null && row == null
    LaunchedEffect(isOpenRowGone) { if (isOpenRowGone) opened = null }
    BackHandler(enabled = row != null) { opened = null }
    if (row != null) SettingsDetail(row, words, onBack = { opened = null }, modifier)
    else SettingsList(sections, words, enabled, onOpen = { opened = it }, modifier)
}
