package agency.android.settings.node

import agency.android.client.reading.Reading
import agency.android.settings.SettingsReadText
import agency.android.settings.SettingsWords
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

/**
 * What the home node says of itself, a fact to a line: where it is (the address the app is paired to), its version, and whether it answers.
 * Only what the node gave is drawn: a bar while a fact is read, and that it could not be read when it could not. There is no version line where the
 * version is not asked for. Below them the way to another home node, which opens the guarded question of leaving this one (what is kept on this
 * phone and not yet sent is said there). It scrolls, so that the button is reached on a low screen too.
 */
@Composable
fun NodeFactsPane(address: String, version: Reading<String, Nothing>?, state: Reading<String, Nothing>, words: SettingsWords,
    onChangeHome: () -> Unit, modifier: Modifier = Modifier) {
    Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 20.dp, vertical = 16.dp)) {
        HorizontalDivider()
        Fact(words.text("node.address"), Reading.Complete(address), words, "node-address")
        if (version != null) Fact(words.text("node.version"), version, words, "node-version")
        Fact(words.text("node.state"), state, words, "node-state")
        OutlinedButton(onClick = onChangeHome, modifier = Modifier.padding(top = 16.dp).testTag("node-change-home")) {
            Text(words.text("node.changeHome"))
        }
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
