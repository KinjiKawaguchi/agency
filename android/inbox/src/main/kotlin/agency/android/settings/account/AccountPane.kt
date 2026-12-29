package agency.android.settings.account

import agency.android.client.reading.Reading
import agency.android.settings.SettingsReadText
import agency.android.settings.SettingsWords
import androidx.compose.foundation.layout.*
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp

/** The account the app is signed in as, by the name its home node gives it: a bar while it is read and that it could not be read when it could not, never a word in its place. */
@Composable
fun AccountPane(name: Reading<String, Nothing>, words: SettingsWords, modifier: Modifier = Modifier) {
    Column(modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        HorizontalDivider()
        Row(Modifier.fillMaxWidth().heightIn(min = 52.dp), verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
            when (name) {
                is Reading.Complete -> Text(name.value, style = androidx.compose.material3.MaterialTheme.typography.titleLarge, modifier = Modifier.testTag("account-name"))
                else -> SettingsReadText(name, words, "account-name-loading")
            }
        }
    }
}
