package agency.android.inbox

import agency.android.client.reading.Reading
import agency.android.settings.*
import agency.android.talk.TalkWords
import agency.android.talk.voice.*
import android.content.res.Configuration
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import com.android.tools.screenshot.PreviewTest

@Preview(name = "phone-light", widthDp = 390, heightDp = 560, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "phone-dark", widthDp = 390, heightDp = 560, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_YES)
annotation class SettingsScreenPreviews

private val words = SettingsWords.forLanguage("ja")
private val talk = TalkWords.forLanguage("ja")

private fun voiceRow(detail: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit = {}) =
    SettingsRow("voice", "声で入力", words.text("about.voice"), Reading.Complete("オン · 日本語"), detail)

@Composable
private fun Frame(content: @Composable () -> Unit) = InboxTheme {
    Surface { Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.TopCenter) { content() } }
}

/** The list as the app lists it today: the voice row alone, under its group. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsListWithTheVoiceRow() = Frame {
    SettingsList(listOf(SettingsSection(SettingsGroup.INPUT, listOf(voiceRow()))), words, true, {}, Modifier.widthIn(max = 460.dp))
}

/** The states a row's value can be in beside a row whose answer is known: being read, and not readable. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsListWithValuesBeingRead() = Frame {
    SettingsList(listOf(
        SettingsSection(SettingsGroup.CONNECTIONS, listOf(
            SettingsRow("node", "ホームノード", null, Reading.Loading) {},
            SettingsRow("speed", "ノードの応答速度", null, Reading.Unreadable<Nothing>(emptyList())) {},
        )),
        SettingsSection(SettingsGroup.INPUT, listOf(voiceRow())),
    ), words, true, {}, Modifier.widthIn(max = 460.dp))
}

/** A row open: the way back, its name and the line it says of itself, then its own screen. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsVoiceRowOpen() = Frame {
    val row = voiceRow {
        VoiceSettingsPane(VoiceChoices(), VoiceAvailability.BOTH, talk, "ja", {}, {}, {}, {}, Modifier.weight(1f),
            service = VoiceService("example.speech", "Example Speech"), showsHeader = false)
    }
    SettingsDetail(row, words, {}, Modifier.widthIn(max = 460.dp))
}

private fun nodeRow(version: Reading<String, Nothing>) =
    SettingsRow("node", "ホームノード", words.text("about.node"), Reading.Complete(words.text("values.connected"))) {
        agency.android.settings.node.NodeFactsPane("node.example", version, Reading.Complete(words.text("values.connected")), words)
    }

/** The home node's row open: where it is, its version and whether it answers. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsNodeRowOpen() = Frame {
    SettingsDetail(nodeRow(Reading.Complete("0.8.0")), words, {}, Modifier.widthIn(max = 460.dp))
}

/** The same while the version is being read: a bar in its place and the other facts as they are. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsNodeRowVersionBeingRead() = Frame {
    SettingsDetail(nodeRow(Reading.Loading), words, {}, Modifier.widthIn(max = 460.dp))
}

private val shotNow = java.time.Instant.parse("2026-11-10T12:00:00Z")

private fun membersRow(detail: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit) =
    SettingsRow("members", "組織のメンバー", words.text("about.members"), Reading.Complete(words.text("values.people", "count" to 3)), detail)

private fun acmePeople(): agency.android.client.organization.members.OrgPeople {
    val phone = agency.android.client.organization.members.MemberDevice("d1", "Alice の iPhone", agency.android.client.organization.members.KeyKind.P256, java.time.Instant.parse("2026-11-10T11:55:00Z"))
    val laptop = agency.android.client.organization.members.MemberDevice("d2", "Chrome", agency.android.client.organization.members.KeyKind.ED25519, java.time.Instant.parse("2026-11-02T09:30:00Z"))
    val alice = agency.android.client.organization.members.OrgMember("alice", "Alice", agency.android.client.organization.members.MemberRole.MEMBER, "ops", false, null, listOf(phone, laptop))
    val bob = agency.android.client.organization.members.OrgMember("bob", "Bob", agency.android.client.organization.members.MemberRole.ANSWERER, null, true, true, emptyList())
    val seat = agency.android.client.organization.members.OrgParty("seat1", "経理", "ops", listOf("請求書", "支払い"), listOf("alice"))
    val vendor = agency.android.client.organization.members.OrgParty("ext", "取引先", null, emptyList(), emptyList())
    val waiting = agency.android.client.organization.members.HeldChange("h1", "add member dave (Dave)", java.time.Instant.parse("2026-11-10T09:00:00Z"))
    return agency.android.client.organization.members.OrgPeople("acme", listOf(alice, bob), listOf(seat), listOf(vendor), listOf(waiting))
}

/** The org's people open: the members with their devices, the seats no one has taken and the external parties. */
@PreviewTest @Preview(name = "phone-light", widthDp = 390, heightDp = 900, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "phone-dark", widthDp = 390, heightDp = 900, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_YES) @Composable
fun SettingsMembersRowOpen() = Frame {
    SettingsDetail(membersRow {
        agency.android.settings.members.MembersPane(listOf(acmePeople()), mapOf("acme" to "Acme"), words, Modifier.weight(1f), now = { shotNow })
    }, words, {}, Modifier.widthIn(max = 460.dp))
}

/** The same when the read failed: it says so and offers to read again; no people, no count. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsMembersReadFailed() = Frame {
    SettingsDetail(membersRow { SettingsReadFailed(words, {}) }, words, {}, Modifier.widthIn(max = 460.dp))
}
