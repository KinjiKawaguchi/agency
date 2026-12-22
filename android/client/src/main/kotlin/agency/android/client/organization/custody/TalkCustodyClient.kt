package agency.android.client.organization.custody

import agency.android.client.inbox.Me
import agency.android.client.inbox.RootChange
import agency.android.client.node.*
import agency.android.client.organization.changes.HeldChanges
import agency.android.client.organization.changes.OrgChangeDesk
import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.organization.changes.says
import kotlinx.serialization.json.*

/** The owner's changes of who may write to a team's agents on the home node; who may ask, and what an answer comes to, are [OrgChangeDesk]'s. */
internal class TalkCustodyClient(viewer: Me, get: (String) -> NodeResponse, channel: WriteChannel) : TeamTalkCustody {
    private val desk = OrgChangeDesk(viewer, get, channel)

    override fun isOffered(org: String): Boolean = desk.isRoot(org)

    override fun read(org: String, team: String): TalkCustodyRead = try {
        val id = pathId(org)
        pathId(team)
        if (!desk.isRoot(id)) TalkCustodyRead.Denied else when (val held = desk.held(id)) {
            is HeldChanges.Ready -> TalkCustodyRead.Ready(heldCustody(held.changes, id, team))
            HeldChanges.Denied -> TalkCustodyRead.Denied
            is HeldChanges.Failed -> TalkCustodyRead.Failed(held.reason)
        }
    } catch (failure: NodeFailure) { TalkCustodyRead.Failed(failure.reason) }

    /** A 200 is the version the root key signed, for the org and team asked. A 503 is the node saying it is busy: it did not take the request. */
    override fun set(org: String, team: String, letsBrowsers: Boolean): OrgChangeWrite = try {
        val body = buildJsonObject {
            putJsonArray("custody") {
                add("hardware")
                if (letsBrowsers) add("browser")
            }
        }.toString()
        desk.send(pathId(org), talkCustodyPath(org, team), body, isBusyRefused = true) { it.says("org", org) && it.says("team", team) }
    } catch (failure: NodeFailure) { OrgChangeWrite.Failed(failure.reason) }
}

/** The newest held change of who may write to [team]'s agents: only that kind, of this org and team. */
internal fun heldCustody(changes: List<RootChange>, org: String, team: String): HeldTalkCustody? = changes
    .lastOrNull { it.org == org && it.team == team && it.kind == "setTalkCustody" }
    ?.let { change -> HeldTalkCustody(change.id, change.custody?.let { letsBrowsersWrite(it) }) }
