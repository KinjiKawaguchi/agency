package agency.android.client.inbox

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement

@Serializable data class Account(val id: String, val label: String)
/** `isRoot`: this node holds the org's root key. Absent from a node older than the field, which is "not known", never `false`. */
@Serializable data class Org(val id: String, val label: String, val teams: List<Team>, val isRoot: Boolean? = null)
@Serializable data class Team(val id: String, val label: String)

/**
 * `hidesTitles`: the node keeps titles and labels off every notification (`/api/me` leaves it out, never `false`, when it does not), so a client that shows one outside the app leaves them out too.
 * `takesHeldApprovals`: the owner's session on a node that gives `rootApprovals` (an older node leaves it out, and a guest never has it), the one sign that the node takes an approval of a held change.
 * `teamNodes`: the owner's team nodes that were silent for 24 hours, on a node that gives `teamNodeNotices`; null, and never an empty list, when the node does not say, and for a guest. */
data class Me(
    val account: Account, val orgs: List<Org>, val rootChanges: List<RootChange>, val isGuest: Boolean, val takesHeldApprovals: Boolean = false,
    val hidesTitles: Boolean = false, val teamNodes: List<agency.android.client.notices.TeamNodeNotice>? = null,
)

@Serializable
internal data class MeWire(
    val account: Account,
    val orgs: List<Org>,
    val rootChanges: List<RootChange>? = null,
)

@Serializable
data class RootChange(
    val id: String, val org: String, val kind: String, val what: String, val receivedAt: String,
    val member: String? = null, val label: String? = null, val device: String? = null,
    /** The fields the other kinds of change are worded from (agency#3829); each is left out when the node writes it in a form this client does not read. */
    @Serializable(with = LenientText::class) val team: String? = null,
    @Serializable(with = LenientText::class) val epic: String? = null,
    @Serializable(with = LenientText::class) val kpi: String? = null,
    @Serializable(with = LenientText::class) val replaces: String? = null,
    @Serializable(with = LenientText::class) val unit: String? = null,
    @Serializable(with = LenientText::class) val value: String? = null,
    @Serializable(with = LenientText::class) val by: String? = null,
    @Serializable(with = LenientCount::class) val weeklyBudgetUsd: Long? = null,
    @Serializable(with = LenientTexts::class) val custody: List<String>? = null,
    @Serializable(with = LenientTexts::class) val changes: List<String>? = null,
    /** The KPI an `addKpi` change asks for. */
    @Serializable(with = LenientNewKpi::class) val newKpi: agency.android.client.held.HeldNewKpi? = null,
) {
    /** The change as it is worded from. */
    val fields: agency.android.client.held.HeldFields get() = agency.android.client.held.HeldFields(
        kind, org, what, member, label, device, team, epic, kpi, replaces, unit, value, by, weeklyBudgetUsd, custody, changes, newKpi = newKpi)
}

@Serializable
data class TeamSnapshot(
    val view: TeamView,
    val mine: List<String>,
    val waitingOnViewer: List<String>,
    val source: SnapshotSource,
    val viewer: String? = null,
)

@Serializable
data class TeamView(val org: String, val team: String, val label: String, val requests: List<Request>, val people: List<Person>)

@Serializable data class Person(val id: String, val label: String)

@Serializable
data class Request(
    val id: String,
    val kind: String,
    val title: String,
    val context: String,
    val from: String,
    val createdAt: String,
    val options: List<RequestOption>,
    val answerWith: AnswerWith,
    val blocks: List<String>,
    val waiting: String? = null,
    val thread: List<Post>? = null,
    val document: String? = null,
    val explanation: JsonElement? = null,
) {
    val isOwnerTurn: Boolean get() = waiting == null || waiting == "owner"
    val isKnownKind: Boolean get() = kind in setOf("question", "proposal", "pendingDecision")
}

@Serializable data class RequestOption(val key: String, val text: String, val isRecommended: Boolean, val detail: String? = null)
@Serializable data class AnswerWith(val kind: String, val target: String)
@Serializable data class Post(val from: String, val text: String, val at: String, val by: String? = null, val choice: String? = null)
