package agency.android.inbox

import agency.android.client.inbox.*
import agency.android.client.text.*
import java.io.File
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

internal fun fixtureInbox(): InboxSnapshot {
    val json = Json { ignoreUnknownKeys = true }
    val folder = File(System.getProperty("agency.fixtures"), "client")
    val me = json.parseToJsonElement(File(folder, "me.json").readText()).jsonObject
    val changes = json.parseToJsonElement(File(folder, "me-root-changes.json").readText()).jsonObject
    return InboxSnapshot(Me(json.decodeFromJsonElement(me.getValue("account")), json.decodeFromJsonElement(me.getValue("orgs")),
        json.decodeFromJsonElement(changes.getValue("rootChanges")), false),
        listOf(json.decodeFromString<TeamSnapshot>(File(folder, "team-snapshot-local.json").readText())))
}

class InboxListTest {
    private val snapshot = fixtureInbox()
    private val entries = snapshot.entries()
    private val request = entries.first { it.request != null }
    private val words = InboxWords.forLanguage("en")

    @Test fun sharedFixturesKeepOwnerCountsAndSignatureGroups() {
        assertEquals(2, entries.count { it.kind == InboxGroup.REQUESTS })
        assertEquals(3, entries.count { it.kind == InboxGroup.SIGNATURES })
        assertEquals(1, snapshot.waitingPeople)
        val unknown = request.copy(request = request.request!!.copy(kind = "future"))
        val team = snapshot.teams.single()
        val replaced = team.copy(view = team.view.copy(requests = listOf(unknown.request!!)), mine = listOf(unknown.request!!.id))
        assertEquals(InboxGroup.REQUESTS, snapshot.copy(teams = listOf(replaced)).entries().first().kind)
        assertFalse(unknown.request!!.isKnownKind)
    }

    @Test fun signatureTitlesUseWebWordsAndKeepUnknownKindsReadable() {
        val japanese = snapshot.entries(InboxWords.forLanguage("ja")).filter { it.change != null }
        assertEquals("組織のメンバー Carol（carol）の追加", japanese[0].title)
        assertEquals("bob のブラウザやアプリ「iPhone」の追加", japanese[1].title)
        assertEquals("bob のブラウザやアプリ d-dbc298251c51 の取り外し", japanese[2].title)
        val rename = snapshot.me.rootChanges.first().copy(kind = "renameDevice", member = "bob", device = "d-dbc298251c51",
            label = "Kitchen tablet", what = "rename device d-dbc298251c51 of bob to Kitchen tablet")
        val renamed = snapshot.copy(me = snapshot.me.copy(rootChanges = listOf(rename)))
        assertEquals("bob のブラウザやアプリ d-dbc298251c51 の名前を「Kitchen tablet」に変える", renamed.entries(InboxWords.forLanguage("ja")).last().title)
        assertEquals("Rename device d-dbc298251c51 of bob to Kitchen tablet", renamed.entries().last().title)
        val unlabelled = snapshot.copy(me = snapshot.me.copy(rootChanges = listOf(rename.copy(label = null))))
        assertEquals("rename device d-dbc298251c51 of bob to Kitchen tablet", unlabelled.entries().last().title)
        val unknown = snapshot.me.rootChanges.first().copy(kind = "future", what = "Future\u202E change")
        val changed = snapshot.copy(me = snapshot.me.copy(rootChanges = listOf(unknown)))
        assertEquals("Future? change", changed.entries().last().title)
        assertEquals(unknown, changed.entries().last().change)
    }

    @Test fun aQuestionAndADecisionWithOptionsOrWithoutAreOneKindBesideSignatures() {
        val team = snapshot.teams.single()
        val question = request.request!!
        val options = listOf(RequestOption("go", "Go", true), RequestOption("wait", "Wait", false))
        val requests = listOf(question.copy(id = "proposal", kind = "proposal", options = options), question.copy(id = "pending", kind = "pendingDecision", options = emptyList()),
            question.copy(id = "plain", options = emptyList()), question.copy(id = "picked", options = options))
        val replaced = team.copy(view = team.view.copy(requests = requests), mine = requests.map { it.id })
        val listed = sections(snapshot.copy(teams = listOf(replaced)).entries(), InboxConditions(kind = InboxGroup.REQUESTS), emptySet())
        assertEquals(listOf(InboxGroup.REQUESTS), listed.map { it.kind })
        assertEquals(4, listed.single().rows.size)
        assertEquals(setOf(true, false), listed.single().rows.map { it.request!!.options.isNotEmpty() }.toSet())
        assertEquals(listOf(InboxGroup.REQUESTS, InboxGroup.SIGNATURES), InboxGroup.entries)
    }

    @Test fun foldedCountsStayAndSearchOpensThemTemporarily() {
        val folded = setOf(InboxGroup.REQUESTS)
        val closed = sections(entries, InboxConditions(), folded).first()
        assertEquals(2, closed.count)
        assertTrue(closed.rows.isEmpty())
        assertTrue(closed.folded)
        val matching = sections(entries, InboxConditions(query = "key"), folded).first()
        assertEquals(1, matching.count)
        assertFalse(matching.folded)
        assertEquals("Make a key?", matching.rows.single().title)
        assertTrue(sections(entries, InboxConditions(), folded).first().folded)
    }

    @Test fun filtersComposeAcrossPlacesAuthorsAndKinds() {
        val other = request.copy(key = "other", org = "other", team = "ops", author = "Writer")
        val all = entries + other
        val places = InboxConditions(places = setOf("acme/app", "other"))
        assertEquals(3, all.count(places::matches))
        val narrowed = places.copy(authors = setOf("Writer"), kind = InboxGroup.REQUESTS)
        assertEquals(listOf(other), all.filter(narrowed::matches))
        assertTrue(all.filter(narrowed.copy(kind = InboxGroup.SIGNATURES)::matches).isEmpty())
        assertEquals(entries.count { it.org == "acme" }, entries.count(InboxConditions(places = setOf("acme"))::matches))
        assertEquals(all, all.filter(InboxConditions()::matches))
    }

    @Test fun everySearchFieldAndPostHitIsAvailable() {
        val base = request.request!!
        val changed = request.copy(title = "Release", author = "Writer", request = base.copy(context = "Background",
            document = "Document words", options = listOf(RequestOption("x", "Choice", true, "Option detail")),
            thread = listOf(Post("lead", "A useful needle in a reply", "2026-12-01T01:00:00Z"))))
        for (query in listOf("release", "background", "Acme", "app", "writer", "document", "choice", "detail", "needle")) {
            assertTrue(query, InboxConditions(query = query).matches(changed))
        }
        val hit = searchHit(changed, "NEEDLE", words)!!
        assertEquals("lead: ", hit.label)
        assertTrue(hit.text.contains("needle"))
        assertEquals(listOf(2..7), matchRanges("a NEEDLE b", "needle"))
        assertTrue(matchRanges("a [ b", "[").isNotEmpty())
        assertFalse(InboxConditions(query = "absent").matches(changed))
    }

    @Test fun newTeamRepliesClearOnOpenWithoutCountingOwnerPosts() {
        val seen = SeenReplies().receive(listOf(request))
        val changed = request.copy(request = request.request!!.copy(thread = request.request!!.thread.orEmpty() +
            listOf(Post("lead", "New answer", "2026-12-01T01:00:00Z"), Post("owner", "My note", "2026-12-01T02:00:00Z", "owner"))))
        assertEquals(1, seen.receive(listOf(changed)).unread(changed))
        val ui = InboxListState(seen = seen).open(changed)
        assertEquals(0, ui.seen.unread(changed))
        assertEquals(changed.key, ui.selected)
        assertEquals(1, seen.unread(changed))
    }

    @Test fun sortDoesNotMutateInput() {
        val ordered = listOf(request.copy(key = "first", waiting = 0), request.copy(key = "second", waiting = 3))
        val result = sections(ordered, InboxConditions(order = InboxOrder.WAITING), emptySet()).single()
        assertEquals(listOf("second", "first"), result.rows.map { it.key })
        assertEquals(listOf("first", "second"), ordered.map { it.key })
    }

    @Test fun displayRulesMatchSharedVectorsWithoutRewritingWireValues() {
        val shared = Json.parseToJsonElement(File(System.getProperty("agency.fixtures"), "label-hidden-chars.json").readText()).jsonObject
        for ((key, render) in listOf("cases" to ::shownLabel, "textCases" to ::shownText)) {
            for (item in shared.getValue(key).jsonArray) {
                val case = item.jsonObject
                assertEquals(case.getValue("printable").jsonPrimitive.content, render(case.getValue("text").jsonPrimitive.content))
            }
        }
        val unsafe = request.request!!.copy(title = "a\u202Eb", context = "a\n\u202Eb")
        val team = snapshot.teams.single()
        val display = snapshot.copy(teams = listOf(team.copy(view = team.view.copy(requests = listOf(unsafe)), mine = listOf(unsafe.id)))).entries().first()
        assertEquals("a?b", display.title)
        assertEquals("a\u202Eb", display.request!!.title)
    }

    @Test fun wordingSubstitutionNeverEvaluatesValuesAsTemplates() {
        assertEquals("From {count}", words.text("card.from", "name" to "{count}", "count" to 3))
        assertEquals("1 post", words.count("card.posts", 1))
        assertEquals("3 posts", words.count("card.posts", 3))
        assertEquals("投稿 3 件", InboxWords.forLanguage("ja").count("card.posts", 3))
        assertEquals("1 request matches.", words.text("applied.matching.one", "shown" to 1))
        assertEquals("条件に合うリクエスト 1 件", InboxWords.forLanguage("ja").text("applied.matching.one", "shown" to 1))
    }
}
