package agency.android.client.inbox

import agency.android.client.node.requireNode

data class RequestKey(val org: String, val team: String, val request: String)
enum class InboxGroup { DECISIONS, QUESTIONS, SIGNATURES }

data class InboxRequest(val key: RequestKey, val orgLabel: String, val teamLabel: String, val request: Request) {
    val group: InboxGroup get() = if (request.kind == "question") InboxGroup.QUESTIONS else InboxGroup.DECISIONS
}

data class InboxSnapshot(val me: Me, val teams: List<TeamSnapshot>) {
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

    /** Only the node says which requests and people wait for the viewer. */
    val requests: List<InboxRequest> get() = teams.flatMap { team ->
        val org = me.orgs.single { it.id == team.view.org }
        team.view.requests.filter { it.id in team.mine && it.isOwnerTurn }.map {
            InboxRequest(RequestKey(org.id, team.view.team, it.id), org.label, team.view.label, it)
        }
    }

    val waitingPeople: Int get() = teams.sumOf { it.waitingOnViewer.size }
}
