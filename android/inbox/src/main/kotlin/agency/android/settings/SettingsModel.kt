package agency.android.settings

import agency.android.client.reading.Reading
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.runtime.Composable

/** The groups of the list, in the order it draws them. A group with no row is not drawn. */
enum class SettingsGroup(val key: String) {
    SECURITY("security"), CONNECTIONS("connections"), ORG("org"), NOTICES("notices"), INPUT("input"), LOOK("look"),
}

/**
 * One row: its name and, when the web has one for it, its value in the list (a row with none says nothing at its end), and the screen it opens, under the name and the line it says of itself. The value is a
 * [Reading] of the text the app or the node gave: only a whole one is drawn as text, a bar stands while it is read, and
 * a read that failed (or that is only in part) says it could not be read.
 */
class SettingsRow(
    val id: String,
    val title: String,
    val about: String?,
    val value: Reading<String, Nothing>?,
    val detail: @Composable ColumnScope.() -> Unit,
)

class SettingsSection(val group: SettingsGroup, val rows: List<SettingsRow>)
