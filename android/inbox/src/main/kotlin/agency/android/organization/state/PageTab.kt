package agency.android.organization.state

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp

/** The height of a tab with its rule: the least a touch target is. */
private val TAB_HEIGHT = 48.dp
private val RULE = 2.dp

/**
 * One tab of a unit page. Its padding is small so that the five tabs a unit page can have fit a phone's width in both languages; a row that
 * is still too narrow scrolls, and the selected tab is always brought into view.
 */
@Composable
internal fun PageTab(label: String, isSelected: Boolean, onClick: () -> Unit) {
    val reveal = remember { BringIntoViewRequester() }
    LaunchedEffect(isSelected) { if (isSelected) reveal.bringIntoView() }
    Column(Modifier.bringIntoViewRequester(reveal).selectable(isSelected, onClick = onClick, role = Role.Tab).width(IntrinsicSize.Max)) {
        Box(Modifier.height(TAB_HEIGHT - RULE).padding(horizontal = 8.dp), contentAlignment = Alignment.Center) {
            Text(label, maxLines = 1, style = MaterialTheme.typography.titleSmall)
        }
        if (isSelected) HorizontalDivider(thickness = RULE, color = MaterialTheme.colorScheme.onSurface) else Spacer(Modifier.height(RULE))
    }
}
