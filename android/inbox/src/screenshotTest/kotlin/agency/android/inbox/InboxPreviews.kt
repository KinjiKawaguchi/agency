package agency.android.inbox

import agency.android.client.reading.Reading

import android.content.res.Configuration
import agency.android.client.inbox.*
import agency.android.client.node.*
import androidx.compose.runtime.*
import androidx.compose.ui.tooling.preview.Preview
import com.android.tools.screenshot.PreviewTest
import kotlinx.serialization.json.*

@Preview(name = "phone-light", widthDp = 390, heightDp = 844, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "phone-dark", widthDp = 390, heightDp = 844, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_YES)
annotation class PhonePreviews

internal fun sample(replica: Boolean = false): InboxSnapshot {
    val json = Json { ignoreUnknownKeys = true }
    val me = json.parseToJsonElement(EmbeddedInboxFixtures.me).jsonObject
    val changes = json.parseToJsonElement(EmbeddedInboxFixtures.me_root_changes).jsonObject
    val team = if (replica) EmbeddedInboxFixtures.team_snapshot_replica else EmbeddedInboxFixtures.team_snapshot_local
    return InboxSnapshot(Me(json.decodeFromJsonElement(me.getValue("account")), json.decodeFromJsonElement(me.getValue("orgs")),
        json.decodeFromJsonElement(changes.getValue("rootChanges")), false), listOf(json.decodeFromString<TeamSnapshot>(team)))
}

@Composable
private fun Show(read: InboxRead, initial: InboxListState = InboxListState()) {
    var ui by remember { mutableStateOf(initial) }
    InboxTheme { InboxScreen(read, ui, { ui = it }, {}, {}) }
}

@PreviewTest @PhonePreviews @Composable fun ReadyInbox() = Show(Reading.Complete(sample()))
@PreviewTest @PhonePreviews @Composable fun LoadingInbox() = Show(Reading.Loading)
@PreviewTest @PhonePreviews @Composable fun FailedInbox() = Show(unreadableInbox(NodeFailure(Failure.TRANSPORT)))
@PreviewTest @PhonePreviews @Composable fun NoMatchingInbox() = Show(Reading.Complete(sample()), InboxListState(InboxConditions(query = "unmatched")))
@PreviewTest @PhonePreviews @Composable fun EmptyInbox() {
    val snapshot = sample()
    Show(Reading.Complete(snapshot.copy(me = snapshot.me.copy(rootChanges = emptyList()), teams = snapshot.teams.map {
        it.copy(view = it.view.copy(requests = emptyList()), mine = emptyList(), waitingOnViewer = emptyList())
    })))
}

@PreviewTest @Preview(name = "wide-list", widthDp = 720, heightDp = 900, locale = "en")
@Composable fun WideList() = Show(Reading.Complete(sample()))

@PreviewTest @Preview(name = "folded", widthDp = 390, heightDp = 844, locale = "en")
@Composable fun FoldedList() = Show(Reading.Complete(sample()), InboxListState(folded = setOf(InboxGroup.QUESTIONS)))

@PreviewTest @Preview(name = "post-hit", widthDp = 390, heightDp = 844, locale = "en")
@Composable fun LongPostHit() {
    val snapshot = sample()
    val team = snapshot.teams.single()
    val request = team.view.requests.first().copy(thread = List(40) { Post("lead", "A long explanation with searchable details. ".repeat(12), "2026-12-01T00:00:00Z") })
    val changed = team.copy(view = team.view.copy(requests = listOf(request)), mine = listOf(request.id))
    Show(Reading.Complete(snapshot.copy(teams = listOf(changed))), InboxListState(InboxConditions(query = "searchable")))
}

@PreviewTest @PhonePreviews @Composable fun AppliedConditions() = Show(Reading.Complete(sample()),
    InboxListState(InboxConditions(places = setOf("acme"), kind = InboxGroup.QUESTIONS)))

@PreviewTest @PhonePreviews @Composable fun FailedReplicaRefresh() {
    val snapshot = sample(replica = true)
    Show(Reading.Complete(snapshot.copy(teams = snapshot.teams.map {
        it.copy(source = it.source.copy(error = "team node unavailable"))
    })))
}
