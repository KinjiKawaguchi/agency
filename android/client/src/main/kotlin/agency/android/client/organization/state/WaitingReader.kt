package agency.android.client.organization.state

import agency.android.client.inbox.TeamSnapshot
import agency.android.client.node.decode
import agency.android.client.node.requireNode

/**
 * The requests of one team that wait for the viewer: those the node lists as the viewer's to decide (`mine`) whose turn is the viewer's, which is the set the
 * inbox lists (`InboxSnapshot.requests`). The answer must be for the team asked, name each request once, and list only requests it holds.
 */
internal fun readWaiting(body: String, org: String, team: String): Int {
    val snapshot = decode<TeamSnapshot>(body)
    requireNode(snapshot.view.org == org && snapshot.view.team == team)
    val ids = snapshot.view.requests.map { it.id }
    requireNode(ids.distinct().size == ids.size && snapshot.mine.distinct().size == snapshot.mine.size && snapshot.mine.all { it in ids })
    return snapshot.view.requests.count { it.id in snapshot.mine && it.isOwnerTurn }
}
