package agency.android.settings

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.*
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

/** From this width the open row's page stands beside the list, as a conversation stands beside the talk list. */
private val SIDE_BY_SIDE_FROM = 720.dp
private val LIST_WIDTH = 340.dp
private const val ACCOUNT_ROW = "account"

/**
 * The settings: a list of rows in groups, and the one row that is open. A row is a [SettingsRow] and one line where the host lists it;
 * nothing else of the screen names it. The row that is open is found among the rows given now, so a row that is gone is not drawn open. A host that wants a row open asks for it by
 * its id in [openRow] and is told in [onAskAnswered] once the screen has answered it: the row is open, or, when it is not among the rows, nothing is (a row that is gone is not drawn
 * open) and the ask is dropped.
 *
 * On a narrow screen the list and the open row's page take turns. On a wide one they stand side by side and a page is always drawn, as on the web: until a row is chosen, the first
 * that is not the account's. That page is not an open row, so a screen that narrows then shows the list.
 */
@Composable
fun SettingsScreen(
    sections: List<SettingsSection>, words: SettingsWords, enabled: Boolean, modifier: Modifier = Modifier,
    openRow: String? = null, onAskAnswered: () -> Unit = {},
) {
    var opened by rememberSaveable { mutableStateOf<String?>(null) }
    LaunchedEffect(openRow) { if (openRow != null) { opened = openRow; onAskAnswered() } }
    val rows = sections.flatMap { it.rows }
    val row = opened?.let { id -> rows.firstOrNull { it.id == id } }
    // Decided by what was drawn, not by the state as it is when the effect runs: an ask taken in the same frame must not be reset by a drawing that did not know it.
    val isOpenRowGone = opened != null && row == null
    LaunchedEffect(isOpenRowGone) { if (isOpenRowGone) opened = null }
    BoxWithConstraints(modifier.fillMaxSize()) {
        val isWide = maxWidth >= SIDE_BY_SIDE_FROM
        val shown = row ?: if (isWide) rows.firstOrNull { it.id != ACCOUNT_ROW } ?: rows.firstOrNull() else null
        BackHandler(enabled = !isWide && row != null) { opened = null }
        Row(Modifier.fillMaxSize()) {
            if (isWide || shown == null) SettingsList(sections, words, enabled, onOpen = { opened = it },
                if (isWide) Modifier.width(LIST_WIDTH).fillMaxHeight() else Modifier.weight(1f), selected = shown?.id)
            if (isWide) VerticalDivider()
            // Keyed by the row, so that what one page remembers is never drawn on another's.
            if (shown != null) key(shown.id) {
                SettingsDetail(shown, words, onBack = if (isWide) null else ({ opened = null }), Modifier.weight(1f))
            }
        }
    }
}
