package agency.android.settings

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier

/**
 * The settings: a list of rows in groups, and the one row that is open. A row is a [SettingsRow] and one line where the host lists it;
 * nothing else of the screen names it. The row that is open is found among the rows given now, so a row that is gone is not drawn open.
 */
@Composable
fun SettingsScreen(sections: List<SettingsSection>, words: SettingsWords, enabled: Boolean, modifier: Modifier = Modifier) {
    var opened by rememberSaveable { mutableStateOf<String?>(null) }
    val row = opened?.let { id -> sections.firstNotNullOfOrNull { section -> section.rows.firstOrNull { it.id == id } } }
    LaunchedEffect(opened != null && row == null) { if (opened != null && row == null) opened = null }
    BackHandler(enabled = row != null) { opened = null }
    if (row != null) SettingsDetail(row, words, onBack = { opened = null }, modifier)
    else SettingsList(sections, words, enabled, onOpen = { opened = it }, modifier)
}
