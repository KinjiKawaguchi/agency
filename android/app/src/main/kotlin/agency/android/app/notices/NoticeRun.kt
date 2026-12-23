package agency.android.app.notices

import agency.android.app.admission.ConversationHomeNode
import agency.android.app.admission.HomeNode
import agency.android.app.admission.credentials.CredentialStore
import agency.android.client.node.Failure
import agency.android.client.node.NodeAddress
import agency.android.client.node.NodeFailure
import agency.android.client.text.shownLabel
import java.security.MessageDigest

/** How a run ended. Only [Told] says anything was posted. */
internal sealed interface NoticeRunResult {
    /** No home, no kept sign-in, or a read that failed: nothing was read or recorded, and the app finds out the next time it is opened. */
    data object Stopped : NoticeRunResult
    /** The node refused the sign-in: nothing was read or recorded. */
    data object Refused : NoticeRunResult
    data class Told(val count: Int) : NoticeRunResult
}

/**
 * Held by a run from its first read of the files to its last write, and by a sign-in or a disconnect while it changes them: the periodic job and the always-connected
 * mode never tell the same thing twice, and a run does not write a record back after a disconnect removed it.
 */
internal object NoticeFilesLock

/**
 * One run of the job that tells what the person has not seen while the app is closed. It reads the kept sign-in and nothing else: it never writes it, never removes it and never
 * opens the browser sign-in, so a token the node refused, or one that cannot be read (a locked phone), only ends the run. It does not take the lease of the app's own admission,
 * since that would make the app's writes fail while it is open.
 */
internal class NoticeRun(
    private val home: NoticeHomeFile,
    private val credentials: CredentialStore,
    private val told: ToldFiles,
    private val node: (NodeAddress, String) -> HomeNode,
    private val post: (List<Notice>) -> Unit,
    private val on: () -> Set<NoticeKind> = { NoticeKind.entries.toSet() },
) {
    fun run(): NoticeRunResult = synchronized(NoticeFilesLock) { read() }

    private fun read(): NoticeRunResult = try {
        val address = home.read()
        val credential = address?.let { credentials.read(it) }
        if (address == null || credential == null) NoticeRunResult.Stopped
        else observe(node(address, credential.token), credential.account)?.let { observed ->
            val plan = plan(observed, told.read())
            // What is turned off is still recorded as told, so that turning it on again does not bring what was there before.
            told.write(plan.told)
            val kinds = on()
            val notices = plan.notices.filter { it.kind in kinds }
            post(notices)
            NoticeRunResult.Told(notices.size)
        } ?: NoticeRunResult.Stopped
    } catch (failure: NodeFailure) {
        if (failure.reason == Failure.NOT_ADMITTED) NoticeRunResult.Refused else NoticeRunResult.Stopped
    } catch (_: Exception) {
        NoticeRunResult.Stopped
    }

    /** The inbox decides: without it nothing is known. The devices, the replies and the team nodes are each left null when they cannot be read. */
    private fun observe(node: HomeNode, account: String): Observed? {
        val snapshot = node.inbox()
        if (snapshot.me.isGuest || snapshot.me.account.id != account) return null
        return Observed(
            account = account,
            hidesTitles = snapshot.me.hidesTitles,
            requests = snapshot.requests.map {
                ObservedRequest(NoticeTarget.Request(it.key.org, it.key.team, it.key.request), shownLabel(it.teamLabel), shownLabel(it.request.title))
            },
            devices = optional { node.devices().requests.map { ObservedDevice(it.deviceId, shownLabel(it.label)) } },
            replies = optional {
                val conversations = (node as? ConversationHomeNode)?.conversations()?.takeIf { it.available && it.canMarkRead && !it.isGuest }
                conversations?.list()?.agents?.mapNotNull { agent ->
                    agent.unread?.let { ObservedReplies(NoticeTarget.Conversation(agent.org, agent.team, agent.talkWith), shownLabel(agent.label), it) }
                }
            },
            heldChanges = snapshot.me.rootChanges.map { change ->
                ObservedHeldChange(change.org, heldChangePushId(change.id), shownLabel(snapshot.me.orgs.firstOrNull { it.id == change.org }?.label ?: change.org))
            },
            teamNodes = snapshot.me.teamNodes?.map { ObservedTeamNode(it.org, it.node, it.since, it.isBack, it.team, it.label, it.teams) },
        )
    }

    private fun <T> optional(read: () -> T?): T? = try { read() } catch (_: Exception) { null }
}

/**
 * What a notice names a held change by, as the node's push does (docs/protocol.md, the `root` kind): 16 hex digits of a hash of its handle, never the handle, since the tag of a
 * notification can be read by any app the person lets read notifications.
 */
internal fun heldChangePushId(handle: String): String =
    MessageDigest.getInstance("SHA-256").digest("agency/push-id/v1$handle".toByteArray(Charsets.UTF_8)).take(8).joinToString("") { "%02x".format(it) }
