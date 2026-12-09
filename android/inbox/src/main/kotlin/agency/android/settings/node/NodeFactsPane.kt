package agency.android.settings.node

import agency.android.client.reading.Reading
import agency.android.settings.SettingsReadText
import agency.android.settings.SettingsWords
import androidx.compose.foundation.layout.*
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

/**
 * What the home node says of itself, a fact to a line: where it is (the address the app is paired to), its version, and whether it answers.
 * Only what the node gave is drawn: a bar while a fact is read, and that it could not be read when it could not.
 */
@Composable
fun NodeFactsPane(address: String, version: Reading<String, Nothing>, state: Reading<String, Nothing>, words: SettingsWords,
    modifier: Modifier = Modifier) {
    Column(modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 16.dp)) {
        HorizontalDivider()
        Fact(words.text("node.address"), Reading.Complete(address), words, "node-address")
        Fact(words.text("node.version"), version, words, "node-version")
        Fact(words.text("node.state"), state, words, "node-state")
    }
}

@Composable
private fun Fact(label: String, value: Reading<String, Nothing>, words: SettingsWords, tag: String) {
    Row(Modifier.fillMaxWidth().heightIn(min = 52.dp).padding(start = 4.dp, end = 16.dp, top = 10.dp, bottom = 10.dp)
        .semantics(mergeDescendants = true) {}, verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(label, Modifier.weight(1f))
        SettingsReadText(value, words, "$tag-loading")
    }
    HorizontalDivider()
}
