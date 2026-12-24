package agency.android.inbox.item

import agency.android.client.inbox.*
import agency.android.inbox.*
import java.io.File
import kotlinx.serialization.json.Json
import org.junit.Assert.*
import org.junit.Test

internal fun fixtureItem(posts: Int = 0): RequestItem {
    val source = fixtureInbox().requestItem(RequestKey("acme", "app", "r-1"))!!
    return source.copy(request = source.request.copy(kind = "proposal", title = "Release the update?", context = "First explanation",
        options = listOf(RequestOption("go", "Release", true, "The checks passed."), RequestOption("wait", "Wait", false)),
        thread = List(posts) { Post("lead", "Reply ${it + 1}", "2026-12-01T00:00:00Z") },
        document = "Document text"))
}

internal fun fixtureReplicaItem(): RequestItem {
    val file = File(System.getProperty("agency.fixtures"), "client/team-snapshot-replica.json")
    val team = Json { ignoreUnknownKeys = true }.decodeFromString<TeamSnapshot>(file.readText())
    val snapshot = fixtureInbox().copy(teams = listOf(team))
    return snapshot.requestItem(RequestKey(team.view.org, team.view.team, team.view.requests.first().id))!!
}

class RequestItemTest {
    private val words = InboxWords.forLanguage("en")

    @Test fun pressingTheChosenOptionTakesTheChoiceBackAndAnotherOptionMovesIt() {
        val chosen = ItemDraft(fixtureItem().key, text = "Comment").afterPress("go")
        assertEquals("go", chosen.choice)
        assertEquals("wait", chosen.afterPress("wait").choice)
        assertNull(chosen.afterPress("go").choice)
        assertEquals("Comment", chosen.afterPress("go").text)
        assertEquals("go", chosen.afterPress("go").afterPress("go").choice)
    }

    @Test fun targetGuardAppliesToReadinessAndEveryResponse() {
        val base = fixtureItem()
        val draft = ItemDraft(base.key, choice = "go", text = "Comment")
        for (target in listOf("", "a".repeat(121), "A B", "a/b", "é", " a", "a\n")) {
            val item = base.copy(request = base.request.copy(answerWith = AnswerWith("answer", target)))
            assertFalse(item.canAnswer)
            assertNull(item.response(draft))
            assertNull(item.response(draft, commentOnly = true))
        }
        val exact = "A9._#-".repeat(20)
        val valid = base.copy(request = base.request.copy(answerWith = AnswerWith("judge", exact)))
        assertEquals(exact, valid.response(draft)!!.answerWith.target)
    }

    @Test fun snapshotKeepsViewerAndUsesNodeAddressing() {
        val snapshot = fixtureInbox()
        val key = RequestKey("acme", "app", "r-1")
        assertEquals("owner", snapshot.requestItem(key)!!.viewer)
        assertEquals(snapshot.me.account.id, snapshot.requestItem(key)!!.accountId)
        assertTrue(snapshot.requestItem(key)!!.isMine)
        assertNull(snapshot.requestItem(key.copy(team = "absent")))
        val other = snapshot.copy(teams = snapshot.teams.map { it.copy(mine = emptyList()) }).requestItem(key)!!
        assertFalse(other.isMine)
        assertFalse(other.canAnswer)
        assertEquals("Make a key?", other.request.title)
        val replica = fixtureReplicaItem()
        assertEquals(SnapshotSourceKind.REPLICA, replica.source.knownKind)
        assertNotNull(replica.source.fetchedAt)
        assertNotNull(replica.source.triedAt)
    }

    @Test fun newestSixRepliesPrecedeTheInitialExplanationAtEveryBoundary() {
        for (count in listOf(0, 6, 7, 40)) {
            val item = fixtureItem(count)
            val folded = PostFeed(item, false, words)
            assertEquals((1..count).toList().reversed().take(6), folded.shown.map { it.id })
            assertEquals((count - 6).coerceAtLeast(0), folded.hidden)
            assertEquals(count > 6, folded.hasOlder)
            assertEquals("First explanation", folded.first.text)
            assertEquals(0, folded.first.id)
            val expanded = PostFeed(item, true, words)
            assertEquals((1..count).toList().reversed(), expanded.shown.map { it.id })
            assertEquals(0, expanded.hidden)
        }
    }

    @Test fun wireChoicesAndViewerNamesAreShownWithoutChangingWireText() {
        val raw = """{"from":"release-seat","text":"Note\u202e\nnext","at":"2026-12-01T00:00:00Z","by":"alice","choice":"go"}"""
        val own = Json.decodeFromString<Post>(raw)
        val base = fixtureItem().copy(people = listOf(Person("other", "Another reader")))
        val request = base.request.copy(thread = listOf(own, own.copy(from = "other", by = "bob", choice = "future\u202e"), own.copy(from = "owner", by = null)))
        val feed = PostFeed(base.copy(request = request), true, words)
        assertEquals(listOf("owner", "Another reader", "You"), feed.shown.map { it.author })
        assertEquals(listOf("Release", "future?", "Release"), feed.shown.map { it.choice })
        assertEquals("Note?\nnext", feed.shown.last().text)
        assertEquals("Note\u202e\nnext", request.thread!!.first().text)
        assertEquals("go", request.thread!!.first().choice)
        assertEquals("You", PostFeed(base.copy(viewer = null, request = request), true, words).shown.last().author)
        val other = request.copy(thread = listOf(own.copy(from = "owner", by = "bob")))
        assertEquals("owner", PostFeed(base.copy(request = other), true, words).shown.single().author)
    }

    @Test fun decidingAndCommentingKeepDifferentChoiceSemantics() {
        val item = fixtureItem().let { it.copy(request = it.request.copy(answerWith = AnswerWith("judge", "TASK-123"))) }
        val empty = ItemDraft(item.key)
        assertNull(item.response(empty))
        val selected = empty.copy(choice = "go", text = "  A note\nwith details  ")
        assertEquals(ItemResponse(item.key, AnswerWith("judge", "TASK-123"), "go", "A note\nwith details"), item.response(selected))
        assertEquals(ItemResponse(item.key, AnswerWith("judge", "TASK-123"), null, "A note\nwith details"), item.response(selected, true))
        assertNull(item.response(selected.copy(choice = "removed")))
        assertNotNull(item.response(selected.copy(choice = "removed"), true))
        assertNull(item.response(selected.copy(text = " \n "), true))
    }

    @Test fun questionsAcceptTextWithoutChoosingAndOpenAnswersNeedText() {
        val item = fixtureItem().let { it.copy(request = it.request.copy(kind = "question")) }
        val draft = ItemDraft(item.key, text = "Could we wait?")
        assertEquals(null, item.response(draft)!!.choice)
        assertNotNull(item.response(draft.copy(choice = "go", text = "")))
        assertNull(item.response(draft, true))
        val open = item.copy(request = item.request.copy(kind = "pendingDecision", options = emptyList()))
        assertNotNull(open.response(draft))
        assertNull(open.response(draft.copy(text = " \t ")))
    }

    @Test fun unknownKindsTurnsActionsAndOtherReadersAreInert() {
        val item = fixtureItem()
        val draft = ItemDraft(item.key, choice = "go", text = "A comment")
        val inert = listOf(item.copy(isMine = false), item.copy(request = item.request.copy(kind = "future")),
            item.copy(request = item.request.copy(waiting = "team")), item.copy(request = item.request.copy(waiting = "future")),
            item.copy(request = item.request.copy(answerWith = AnswerWith("future", "r-1"))),
            item.copy(request = item.request.copy(answerWith = AnswerWith("answer", ""))))
        inert.forEach { assertNull(it.response(draft)); assertNull(it.response(draft, true)) }
    }

    @Test fun draftsCannotTravelToAnotherRequestOrOrg() {
        val item = fixtureItem()
        val draft = ItemDraft(item.key, choice = "go", text = "A note")
        assertEquals(draft, draft.forItem(item))
        for (key in listOf(item.key.copy(request = "r-2"), item.key.copy(org = "other"))) {
            val other = item.copy(key = key)
            assertEquals(ItemDraft(key), draft.forItem(other))
            assertNull(other.response(draft))
        }
    }

    @Test fun wordsGivenBackKeepAPlaceOnlyWhereItIsTrueOfAllOfThem() {
        val key = fixtureItem().key
        val costs = agency.android.client.inbox.places.Place("costs", "Costs")
        val dates = agency.android.client.inbox.places.Place("dates", "Dates")
        fun draft(text: String, place: agency.android.client.inbox.places.Place? = null, choice: String? = null) = ItemDraft(key, choice, text, place)
        assertEquals(draft("old", costs, "go"), draft("old", costs, "go").givenBack(null))
        assertEquals(draft("old", costs, "wait"), draft("old", costs, "go").givenBack(draft(" ", choice = "wait")))
        assertEquals(draft("old", dates, "go"), draft("old", costs, "go").givenBack(draft("", dates)))
        assertEquals(draft("new", dates, "go"), draft("", costs, "go").givenBack(draft("new", dates)))
        assertEquals(draft("old\n\nnew", costs), draft("old", costs).givenBack(draft("new", costs)))
        assertEquals(draft("old\n\nnew"), draft("old", costs).givenBack(draft("new", dates)))
        assertEquals(draft("old\n\nnew"), draft("old").givenBack(draft("new", dates)))
        assertEquals(draft("old\n\nnew"), draft("old", costs).givenBack(draft("new")))
    }

    @Test fun anOpenRequestWithADecisionHeldAtTheNodeIsNotAnsweredAgain() {
        val snapshot = fixtureInbox()
        val team = snapshot.teams.single { it.view.org == "acme" && it.view.team == "app" }
        val requests = team.view.requests.map { if (it.id == "r-1") it.copy(options = listOf(RequestOption("go", "Release", true))) else it }
        val withOptions = snapshot.copy(teams = listOf(team.copy(view = team.view.copy(requests = requests))))
        fun open(choice: String?, isHeld: Boolean = true) = withOptions
            .copy(queued = if (isHeld) listOf(QueuedSend("acme", "app", "answer", "r-1", choice)) else emptyList())
            .requestItem(RequestKey("acme", "app", "r-1"))!!
        assertTrue(open(null, isHeld = false).canAnswer)
        assertFalse(open("go").canAnswer)
        assertTrue("a comment decides nothing", open(null).canAnswer)
    }
}
