package agency.android.client.inbox

import agency.android.client.node.requireNode

data class RequestKey(val org: String, val team: String, val request: String)
/**
 * What the inbox sorts its entries by: a request waits for the member's answer, whatever its kind (the owner does not tell a question and a decision apart there),
 * and a change waits for the root key's signature.
 */
enum class InboxGroup { REQUESTS, SIGNATURES }

data class InboxRequest(val key: RequestKey, val orgLabel: String, val teamLabel: String, val request: Request) {
    val group: InboxGroup get() = InboxGroup.REQUESTS
}

/**
 * `refusedLater`: what the team's nodes refused after the home node took it ([RefusedLater]). `queued`: what the home node took and the team has not applied yet
 * ([QueuedSend]). Both are read from the node's decision log with the inbox.
 */
data class InboxSnapshot(val me: Me, val teams: List<TeamSnapshot>, val refusedLater: List<RefusedLater> = emptyList(), val queued: List<QueuedSend> = emptyList()) {
    init {
        requireNode(me.orgs.map { it.id }.distinct().size == me.orgs.size)
        val expected = me.orgs.flatMap { org -> org.teams.map { org.id to it.id } }
        val actual = teams.map { it.view.org to it.view.team }
        requireNode(expected.toSet().size == expected.size && actual.toSet().size == actual.size)
        requireNode(expected.toSet() == actual.toSet())
        teams.forEach { team ->
            val ids = team.view.requests.map { it.id }
            requireNode(ids.distinct().size == ids.size)
            requireNode(team.mine.all { it in ids })
        }
    }

    /** Only the node says which requests and people wait for the viewer; one whose decision is still on its way is not decided again. */
    val requests: List<InboxRequest> get() = teams.flatMap { team ->
        val org = me.orgs.single { it.id == team.view.org }
        team.view.requests.filter { request ->
            request.id in team.mine && request.isOwnerTurn && queued.none { it.decides(org.id, team.view.team, request) }
        }.map {
            InboxRequest(RequestKey(org.id, team.view.team, it.id), org.label, team.view.label, it)
        }
    }

    val waitingPeople: Int get() = teams.sumOf { it.waitingOnViewer.size }
}
