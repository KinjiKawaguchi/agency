package agency.android.inbox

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

private fun sample(replica: Boolean = false): InboxSnapshot {
    val json = Json { ignoreUnknownKeys = true }
    fun file(name: String) = checkNotNull(InboxWords::class.java.getResourceAsStream("/$name.json")).bufferedReader().use { it.readText() }
    val me = json.parseToJsonElement(file("me")).jsonObject
    val changes = json.parseToJsonElement(file("me-root-changes")).jsonObject
    return InboxSnapshot(Me(json.decodeFromJsonElement(me.getValue("account")), json.decodeFromJsonElement(me.getValue("orgs")),
        json.decodeFromJsonElement(changes.getValue("rootChanges")), false), listOf(json.decodeFromString<TeamSnapshot>(file(if (replica) "team-snapshot-replica" else "team-snapshot-local"))))
}

@Composable
private fun Show(read: InboxRead, initial: InboxListState = InboxListState()) {
    var ui by remember { mutableStateOf(initial) }
    InboxTheme { InboxScreen(read, ui, { ui = it }, {}, {}) }
}

@PreviewTest @PhonePreviews @Composable fun ReadyInbox() = Show(InboxRead.Ready(sample()))
@PreviewTest @PhonePreviews @Composable fun LoadingInbox() = Show(InboxRead.Loading)
@PreviewTest @PhonePreviews @Composable fun FailedInbox() = Show(InboxRead.Failed(NodeFailure(Failure.TRANSPORT)))
@PreviewTest @PhonePreviews @Composable fun NoMatchingInbox() = Show(InboxRead.Ready(sample()), InboxListState(InboxConditions(query = "unmatched")))
@PreviewTest @PhonePreviews @Composable fun EmptyInbox() {
    val snapshot = sample()
    Show(InboxRead.Ready(snapshot.copy(me = snapshot.me.copy(rootChanges = emptyList()), teams = snapshot.teams.map {
        it.copy(view = it.view.copy(requests = emptyList()), mine = emptyList(), waitingOnViewer = emptyList())
    })))
}

@PreviewTest @Preview(name = "wide-list", widthDp = 720, heightDp = 900, locale = "en")
@Composable fun WideList() = Show(InboxRead.Ready(sample()))

@PreviewTest @Preview(name = "folded", widthDp = 390, heightDp = 844, locale = "en")
@Composable fun FoldedList() = Show(InboxRead.Ready(sample()), InboxListState(folded = setOf(InboxGroup.QUESTIONS)))

@PreviewTest @Preview(name = "post-hit", widthDp = 390, heightDp = 844, locale = "en")
@Composable fun LongPostHit() {
    val snapshot = sample()
    val team = snapshot.teams.single()
    val request = team.view.requests.first().copy(thread = List(40) { Post("lead", "A long explanation with searchable details. ".repeat(12), "2026-12-01T00:00:00Z") })
    val changed = team.copy(view = team.view.copy(requests = listOf(request)), mine = listOf(request.id))
    Show(InboxRead.Ready(snapshot.copy(teams = listOf(changed))), InboxListState(InboxConditions(query = "searchable")))
}

@PreviewTest @PhonePreviews @Composable fun AppliedConditions() = Show(InboxRead.Ready(sample()),
    InboxListState(InboxConditions(places = setOf("acme"), kind = InboxGroup.QUESTIONS)))

@PreviewTest @PhonePreviews @Composable fun FailedReplicaRefresh() {
    val snapshot = sample(replica = true)
    Show(InboxRead.Ready(snapshot.copy(teams = snapshot.teams.map {
        it.copy(source = it.source.copy(error = "team node unavailable"))
    })))
}
