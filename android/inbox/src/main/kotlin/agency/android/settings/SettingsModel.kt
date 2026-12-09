package agency.android.settings

import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.runtime.Composable

/** The groups of the list, in the order it draws them. A group with no row is not drawn. */
enum class SettingsGroup(val key: String) {
    SECURITY("security"), CONNECTIONS("connections"), ORG("org"), NOTICES("notices"), INPUT("input"), LOOK("look"),
}

/** What a row says of itself at the end of its line in the list. */
sealed interface SettingsValue {
    /** The node (or the app) has answered: its words, as given. */
    data class Text(val text: String) : SettingsValue

    /** The answer has not come: a bar where the value will be, and the row's own words stay. */
    data object Loading : SettingsValue

    /** The read failed: it says so, and never a stand-in for the value. */
    data object Unreadable : SettingsValue
}

/** One row: its name and value in the list, and the screen it opens, under the name and the line it says of itself. */
class SettingsRow(
    val id: String,
    val title: String,
    val about: String?,
    val value: SettingsValue,
    val detail: @Composable ColumnScope.() -> Unit,
)

class SettingsSection(val group: SettingsGroup, val rows: List<SettingsRow>)
