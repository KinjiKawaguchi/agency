package agency.android.inbox

import agency.android.client.organization.claims.*
import agency.android.client.organization.members.OrgParty
import agency.android.client.organization.members.OrgPeople
import agency.android.client.reading.Reading
import agency.android.settings.*
import agency.android.settings.members.*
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

/** A wide screen: the list, and beside it the page of its first row until one is chosen, that row marked. */
@PreviewTest @Preview(name = "wide-light", widthDp = 900, heightDp = 560, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "wide-dark", widthDp = 900, heightDp = 560, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_YES) @Composable
fun SettingsListBesideThePage() = Frame {
    val device = { id: String, name: String -> agency.android.client.pairing.Device(id, "KEY-$id", name) }
    val list = agency.android.client.pairing.DeviceList(listOf(agency.android.client.pairing.OrgDevices("acme",
        listOf(device("d1", "Chrome (MacBook)"), device("d2", "Safari (MacBook)"), device("d3", "Agency (Pixel)")))), emptyList())
    SettingsScreen(listOf(
        SettingsSection(SettingsGroup.SECURITY, listOf(devicesRow { agency.android.settings.devices.DevicesPane(list, Modifier.weight(1f)) }, confirmRow(true))),
        SettingsSection(SettingsGroup.CONNECTIONS, listOf(nodeRow(Reading.Complete("0.8.0")))),
        SettingsSection(SettingsGroup.INPUT, listOf(voiceRow())),
    ), words, true)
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

private fun accountRow(name: Reading<String, Nothing>) =
    SettingsRow("account", "アカウント", null, name) { agency.android.settings.account.AccountPane(name, words, {}) }

/** The account's row open: the name the home node gives it, and the way to change the home node. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsAccountRowOpen() = Frame {
    SettingsDetail(accountRow(Reading.Complete("alice")), words, {}, Modifier.widthIn(max = 460.dp))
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
    return agency.android.client.organization.members.OrgPeople("acme", listOf(alice, bob), listOf(seat), listOf(vendor), listOf(waiting),
        listOf(agency.android.client.organization.members.MemberNode("host", "ホスト")), agents = 9)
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

private fun historyRow(detail: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit) =
    SettingsRow("history", "組織の変更履歴", words.text("about.history"), null, detail)

private fun acmeHistory(): agency.android.client.organization.history.HistoryPage {
    val valid = agency.android.client.organization.history.SignatureCheck.VALID
    val first = agency.android.client.organization.history.HistoryEntry(1, true, java.time.Instant.parse("2026-11-02T09:30:00Z"), valid, "root key ab12", true, null,
        listOf("add member alice (Alice)", "add team app"))
    val gap = agency.android.client.organization.history.HistoryEntry(2, false, null, null, null, null, null, emptyList())
    val bad = agency.android.client.organization.history.HistoryEntry(3, true, java.time.Instant.parse("2026-11-09T11:55:00Z"),
        agency.android.client.organization.history.SignatureCheck.INVALID, null, false, 1, listOf("set budget of app to 200"))
    val unchecked = agency.android.client.organization.history.HistoryEntry(4, true, java.time.Instant.parse("2026-11-10T09:00:00Z"),
        agency.android.client.organization.history.SignatureCheck.NOT_CHECKED, null, null, null, emptyList())
    return agency.android.client.organization.history.HistoryPage("acme", listOf(first, gap, bad, unchecked), false)
}

/** The org's history open, newest first: a kept version with its key, a version the node does not keep, one whose signature is not valid and forks, and one not checked. */
@PreviewTest @Preview(name = "phone-light", widthDp = 390, heightDp = 1100, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "phone-dark", widthDp = 390, heightDp = 1100, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_YES) @Composable
fun SettingsHistoryRowOpen() = Frame {
    SettingsDetail(historyRow {
        agency.android.settings.history.HistoryPane(listOf(acmeHistory()), mapOf("acme" to "Acme"), words, Modifier.weight(1f), now = { shotNow })
    }, words, {}, Modifier.widthIn(max = 460.dp))
}

private fun devicesRow(detail: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit) =
    SettingsRow("browsers", "署名に使うブラウザとアプリ", words.text("about.browsers"), Reading.Complete(words.text("values.count", "count" to 3)), detail)

/** The browsers and apps that sign, open: the account's devices by their names, never a key. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsDevicesRowOpen() = Frame {
    val device = { id: String, name: String -> agency.android.client.pairing.Device(id, "KEY-$id", name) }
    val list = agency.android.client.pairing.DeviceList(listOf(agency.android.client.pairing.OrgDevices("acme",
        listOf(device("d1", "Chrome (MacBook)"), device("d2", "Safari (MacBook)"), device("d3", "Agency (Pixel)")))), emptyList())
    SettingsDetail(devicesRow { agency.android.settings.devices.DevicesPane(list, Modifier.weight(1f)) }, words, {}, Modifier.widthIn(max = 460.dp))
}

/** The devices with their removal: this app's own row marked 「この端末」 and without a button, the others with 登録を解除 and the day they were added where the node gives one, and at the foot the notice of a removal that went through in one org. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsDevicesRemovalOpen() = Frame {
    val device = { org: String, name: String, key: String, at: String? -> agency.android.client.pairing.Device("$org-${key.lowercase()}", key, name, at) }
    val list = agency.android.client.pairing.DeviceList(listOf(
        agency.android.client.pairing.OrgDevices("acme", listOf(device("acme", "Agency (Pixel)", "KEY-own", "2026-12-02T09:30:00Z"),
            device("acme", "Chrome (MacBook)", "KEY-mac", "2026-12-05T09:30:00Z"), device("acme", "予備のスマホ", "KEY-ph", null))),
        agency.android.client.pairing.OrgDevices("studio", listOf(device("studio", "Agency (Pixel)", "KEY-own", null), device("studio", "予備のスマホ", "KEY-ph", null))),
    ), emptyList())
    val removal = agency.android.settings.devices.DeviceRemovalUi("KEY-own", mapOf("acme" to "Acme", "studio" to "Studio"),
        agency.android.settings.devices.RemovalUiState(notice = agency.android.settings.devices.RemovalNotice(
            words.text("devices.remove.removedFrom", "label" to "Safari (MacBook)", "orgs" to "Acme"))), {}, {}, {}, {})
    SettingsDetail(devicesRow { agency.android.settings.devices.DevicesRemovalPane(list, words, removal, Modifier.weight(1f)) }, words, {}, Modifier.widthIn(max = 460.dp))
}

/** This app's key in Acme and not in Studio, before it is asked for: the orgs that lack it are named, with the button that opens the inbox's pairing card on the first of them. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsDevicesLackingOrg() = Frame {
    SettingsDetail(devicesRow { agency.android.settings.devices.DevicesRemovalPane(lackingList(isAsked = false), words, lackingRemoval(), Modifier.weight(1f)) }, words, {}, Modifier.widthIn(max = 460.dp))
}

/** The same once the request is made: the waiting line and this app's pairing code, and no button. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsDevicesLackingWaiting() = Frame {
    SettingsDetail(devicesRow { agency.android.settings.devices.DevicesRemovalPane(lackingList(isAsked = true), words, lackingRemoval(), Modifier.weight(1f)) }, words, {}, Modifier.widthIn(max = 460.dp))
}

private fun lackingList(isAsked: Boolean) = agency.android.client.pairing.DeviceList(listOf(
    agency.android.client.pairing.OrgDevices("acme", listOf(agency.android.client.pairing.Device("acme-own", "KEY-own", "Agency (Pixel)", "2026-12-02T09:30:00Z"),
        agency.android.client.pairing.Device("acme-mac", "KEY-mac", "Chrome (MacBook)", "2026-12-05T09:30:00Z"))),
    agency.android.client.pairing.OrgDevices("studio", listOf(agency.android.client.pairing.Device("studio-mac", "KEY-mac", "Chrome (MacBook)", null))),
), if (isAsked) listOf(agency.android.client.pairing.DeviceRequest("KEY-own", "acme-own", "7F3A-91C2", "Agency (Pixel)")) else emptyList())

private fun lackingRemoval() = agency.android.settings.devices.DeviceRemovalUi("KEY-own", mapOf("acme" to "Acme", "studio" to "Studio"),
    agency.android.settings.devices.RemovalUiState(), {}, {}, {}, {}, "7F3A-91C2")

private fun speedRow(detail: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit) =
    SettingsRow("speed", words.text("rows.speed"), words.text("about.speed"), Reading.Complete("5 ミリ秒 以下"), detail)

/** The node's response times open: the period chosen, the in-node reads against the budget (one route over it), an objective, and the routes by group, each with the bucket its percentiles fall in. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsSpeedRowOpen() = Frame {
    val buckets = { counts: Map<Int, Long> -> List(agency.android.client.metrics.BUCKET_COUNT) { counts[it] ?: 0L } }
    val serve = { name: String, group: String, counts: Map<Int, Long> -> agency.android.client.metrics.LatencySeries(agency.android.client.metrics.SeriesKind.SERVE, name, "2xx",
        group, null, null, true, buckets(counts).sum(), 0, 0.0, buckets(counts), null, null, null, emptyList()) }
    val metrics = agency.android.client.metrics.Metrics(shotNow, shotNow, shotNow, 100.0,
        listOf(agency.android.client.metrics.Objective("desk", 100.0, agency.android.client.metrics.ObjectiveState.NOT_MET, 500.0)),
        listOf(serve("GET /api/me", "desk", mapOf(2 to 80L, 4 to 20L)), serve("GET /api/orgs/{org}/teams", "teams", mapOf(3 to 40L, 8 to 10L))))
    val state = agency.android.settings.speed.SpeedState(1, Reading.Complete(agency.android.client.metrics.MetricsRead.Ready(metrics)), {}, {})
    SettingsDetail(speedRow { agency.android.settings.speed.SpeedPane(state, words, Modifier.weight(1f)) }, words, {}, Modifier.widthIn(max = 460.dp))
}

private fun noticesRow(detail: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit) =
    SettingsRow("notices", words.text("notices.title"), words.text("about.notices"), Reading.Complete(words.text("values.count", "count" to 3)), detail)

/** Where notices are sent, open: each browser and app by its name, its kind and when it registered; nothing that identifies an endpoint or a token. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsNoticesRowOpen() = Frame {
    val place = { kind: agency.android.client.notices.DestinationKind, id: String, name: String, at: String ->
        agency.android.client.notices.Destination(kind, id, name, java.time.Instant.parse(at)) }
    val list = agency.android.client.notices.DestinationList(listOf(
        place(agency.android.client.notices.DestinationKind.BROWSER, "b1", "Chrome (MacBook)", "2026-11-10T09:30:00Z"),
        place(agency.android.client.notices.DestinationKind.BROWSER, "b2", "Safari (MacBook)", "2026-11-05T09:30:00Z"),
        place(agency.android.client.notices.DestinationKind.APP, "a1", "iPhone", "2026-10-20T09:30:00Z")))
    SettingsDetail(noticesRow { agency.android.settings.notices.DestinationsPane(list, words, Modifier.weight(1f), now = { shotNow }) }, words, {}, Modifier.widthIn(max = 460.dp))
}

private fun pluginsRow(detail: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit) =
    SettingsRow("plugins", words.text("rows.plugins"), words.text("about.plugins"), Reading.Complete(words.text("values.pluginsOn", "count" to 2)), detail)

/** The plugins the node can run, open: the ones that are on with where they are attached and their keys, one that can be turned on, one switch out and one that was refused. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsPluginsRowOpen() = Frame {
    val unit = { id: String -> agency.android.client.organization.plugins.UnitRef("acme", id) }
    val key = { name: String, isSet: Boolean -> agency.android.client.organization.plugins.PluginKey(name, isSet) }
    val plugins = listOf(
        agency.android.client.organization.plugins.PluginEntry("maintenance", "保守の状態", "GitHub の保守の状態", true, listOf(unit("app"), unit("site")), true, listOf(key("GITHUB_TOKEN", true))),
        agency.android.client.organization.plugins.PluginEntry("delivery", "届けるまでの時間", "マージまでの時間", true, emptyList(), true, emptyList()),
        agency.android.client.organization.plugins.PluginEntry("evaluation", "開発の数字", "チームの数字", false, emptyList(), true, null))
    SettingsDetail(pluginsRow {
        agency.android.settings.plugins.PluginsPane(plugins, mapOf("evaluation" to true),
            mapOf("delivery" to agency.android.settings.plugins.SwitchFailure.REFUSED), { _, _ -> }, { null }, words, Modifier.weight(1f))
    }, words, {}, Modifier.widthIn(max = 460.dp))
}

private fun confirmRow(isOn: Boolean, detail: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit = {}) =
    SettingsRow("confirm", words.text("rows.confirm"), words.text("about.confirm"), Reading.Complete(agency.android.settings.confirm.confirmValue(isOn, words)), detail)

/** The security group once the confirmation's box is ticked: the row stands after the browsers and apps and says 表示しない. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsListWithTheConfirmRowOff() = Frame {
    SettingsList(listOf(SettingsSection(SettingsGroup.SECURITY, listOf(
        SettingsRow("browsers", "署名に使うブラウザとアプリ", words.text("about.browsers"), Reading.Complete(words.text("values.count", "count" to 3))) {},
        confirmRow(false)))), words, true, {}, Modifier.widthIn(max = 460.dp))
}

/** The confirmation before a decision, open with its switch off: what pressing 決める does, and the hint that quotes the box's own words. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsConfirmRowOpenOff() = Frame {
    SettingsDetail(confirmRow(false) { agency.android.settings.confirm.ConfirmPane(false, {}, words, Modifier.weight(1f)) }, words, {}, Modifier.widthIn(max = 460.dp))
}

/** The same with the switch on: a confirmation comes before every decision. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsConfirmRowOpenOn() = Frame {
    SettingsDetail(confirmRow(true) { agency.android.settings.confirm.ConfirmPane(true, {}, words, Modifier.weight(1f)) }, words, {}, Modifier.widthIn(max = 460.dp))
}

private fun claim(seat: String, label: String, device: String, code: String) = WaitingClaim("acme.$seat", "acme", seat, label, device, code, shotNow)

private fun claimsOf(vararg waiting: WaitingClaim, outcomes: Map<String, ClaimOutcome> = emptyMap()) = SeatClaimsState(
    ClaimsRead.Ready(waiting.toList()), emptySet(), outcomes, confirm = {}, reject = {}, retry = {}, makeLink = { _, _, _ -> ClaimWrite.NotKnown },
)

private val claimPeople = OrgPeople(
    "acme", emptyList(),
    listOf("finance" to "経理", "sales" to "営業", "audit" to "監査").map { (id, label) -> OrgParty(id, label, null, emptyList(), emptyList()) },
    emptyList(),
    listOf(agency.android.client.organization.members.HeldChange("h2", "take seat audit", shotNow,
        agency.android.client.held.HeldFields("claimSeat", "acme", "take seat audit", member = "audit", label = "監査", device = "d-8d1402c75ab9"))),
    canInvite = true,
)

/** Someone who waits for approval, someone whose approval waits for the root key, and a seat that offers its claim link. */
@PreviewTest @Preview(name = "phone-light", widthDp = 390, heightDp = 1000, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "phone-dark", widthDp = 390, heightDp = 1000, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_YES) @Composable
fun SettingsMembersClaims() = Frame {
    MembersPane(
        listOf(claimPeople), mapOf("acme" to "Acme"), words, now = { shotNow },
        claims = claimsOf(
            claim("sales", "営業", "Windows の Firefox", "3f2a-9c01-77be"), claim("audit", "監査", "iPhone の Safari", "8d14-02c7-5ab9"),
            outcomes = mapOf("acme.audit" to ClaimOutcome.HELD),
        ),
    )
}

/** Someone the node is asking about on its own screen, and someone it would ask about once the approval is sent again. */
@PreviewTest @Preview(name = "phone-light", widthDp = 390, heightDp = 1000, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "phone-dark", widthDp = 390, heightDp = 1000, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_YES) @Composable
fun SettingsMembersClaimsOnMac() = Frame {
    MembersPane(
        listOf(claimPeople), mapOf("acme" to "Acme"), words, now = { shotNow },
        claims = claimsOf(
            claim("sales", "営業", "Windows の Firefox", "3f2a-9c01-77be").copy(screenPrompt = ScreenPrompt.UP),
            claim("audit", "監査", "iPhone の Safari", "8d14-02c7-5ab9").copy(screenPrompt = ScreenPrompt.READY),
        ),
    )
}

@Composable
private fun ClaimForm(email: String, came: ClaimWrite<ClaimLink>?) = Frame { ClaimLinkForm("経理", email, came, false, words, {}, {}, {}) }

/** The sheet's form before a link is made. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsClaimLinkAsk() = ClaimForm("carol@example.com", null)

/** The link to copy, once it is made. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsClaimLinkMade() = ClaimForm("", ClaimWrite.Done(ClaimLink("https://acme.example/claim#code=4hT9kQ2mZr8wVb1nXc6yPd", false)))

/** An address the node refused. */
@PreviewTest @SettingsScreenPreviews @Composable
fun SettingsClaimLinkRefused() = ClaimForm("bob@example.com", ClaimWrite.Refused(409, "claimEmailIsGuest"))
