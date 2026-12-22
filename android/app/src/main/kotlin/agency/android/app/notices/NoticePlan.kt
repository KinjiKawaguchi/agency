package agency.android.app.notices

/**
 * What one read of the home node found that a person may be told of while the app is closed. A list the node did not give is null, so that what was told of it is kept as it was
 * and nothing is told from a read that could not see it.
 */
internal data class Observed(
    val account: String,
    val hidesTitles: Boolean,
    val requests: List<ObservedRequest>,
    val devices: List<ObservedDevice>?,
    val replies: List<ObservedReplies>?,
    val heldChanges: List<ObservedHeldChange>,
    val teamNodes: List<ObservedTeamNode>? = null,
)

internal data class ObservedRequest(val target: NoticeTarget.Request, val teamLabel: String, val title: String) {
    val key: String get() = "${target.org}/${target.team}/${target.request}"
}
internal data class ObservedDevice(val id: String, val label: String)

/** A change held for the owner's signature: which one it is, by the id the node's own push gives it, and the org it changes. What it changes is not read out of the inbox. */
internal data class ObservedHeldChange(val org: String, val pushId: String, val orgLabel: String) {
    val key: String get() = "$org/$pushId"
}

/** One silence of a team's node, of 24 hours or more: going on, or over ([isBack]). [key] names the silence in both states, [place] the node. */
internal data class ObservedTeamNode(val org: String, val node: String, val since: String, val isBack: Boolean, val team: String, val label: String, val teams: Long) {
    val place: String get() = "$org/$node"
    val key: String get() = "$place/$since"
}

/** `unread` is the node's count of the agent's replies after the read mark of the conversation. */
internal data class ObservedReplies(val target: NoticeTarget.Conversation, val agentLabel: String, val unread: Long) {
    val place: String get() = "${target.org}/${target.team}/${target.talkWith}"
}

/** A notice of the system. A label or a title that the node keeps off notifications is null, and never a word of a reply is in one. */
internal sealed interface Notice {
    /** What makes two notices the same one: a second read of the same thing replaces the notification and does not stack a copy. */
    val tag: String

    /** Where a tap on the notice goes. */
    val target: NoticeTarget

    data class Reply(override val tag: String, val agentLabel: String?, override val target: NoticeTarget.Conversation) : Notice
    data class Request(override val tag: String, val teamLabel: String?, val title: String?, override val target: NoticeTarget.Request) : Notice
    data class Device(override val tag: String, val label: String?) : Notice {
        override val target: NoticeTarget get() = NoticeTarget.Devices
    }
    data class HeldChange(override val tag: String, val orgLabel: String?) : Notice {
        override val target: NoticeTarget get() = NoticeTarget.HeldChanges
    }

    /** [name] is the team's label, or its org and id when the node keeps labels off notifications, as the push says it; [teams] is how many wait on the node. */
    data class TeamNode(override val tag: String, val name: String, val teams: Long, val isBack: Boolean) : Notice {
        override val target: NoticeTarget get() = NoticeTarget.Inbox
    }
}

/**
 * What was told, kept on the device and never sent to a node. `heldChanges` is null in a record that says nothing of them (one written by an app that did not tell them): the
 * changes that are there are then recorded and not told, as at a first read. `teamNodes` are the silences told that have not ended.
 */
internal data class Told(
    val account: String, val requests: Set<String>, val devices: Set<String>, val replies: Map<String, Long>, val heldChanges: Set<String>? = null,
    val teamNodes: Set<String> = emptySet(),
)

internal data class Plan(val notices: List<Notice>, val told: Told)

internal const val TOLD_LIMIT = 500

/**
 * What to tell, given what was read and what was told. The first read of an account tells nothing and only records what is there, as the desktop app does, so that a sign-in
 * does not bring every old request at once. A request, a device or a held change is told once while it waits; a conversation is told when its unread count is above the count told for it, and
 * the told count follows the node's down, so that the next reply after another device read is told. A team's node is told once when its silence appears, and once when that
 * silence, told before, is over.
 */
internal fun plan(observed: Observed, told: Told?): Plan {
    val first = told == null || told.account != observed.account
    val before = if (first) null else told
    val requests = observed.requests.take(TOLD_LIMIT)
    val devices = observed.devices?.take(TOLD_LIMIT)
    val replies = observed.replies?.take(TOLD_LIMIT)
    val heldChanges = observed.heldChanges.take(TOLD_LIMIT)
    val teamNodes = observed.teamNodes?.take(TOLD_LIMIT)

    val notices = buildList {
        if (before != null) {
            requests.filter { it.key !in before.requests }.forEach { add(Notice.Request("request/${it.key}", it.teamLabel.unlessHidden(observed), it.title.unlessHidden(observed), it.target)) }
            devices?.filter { it.id !in before.devices }?.forEach { add(Notice.Device("device/${it.id}", it.label.unlessHidden(observed))) }
            replies?.filter { it.unread > (before.replies[it.place] ?: 0L) }?.forEach { add(Notice.Reply("reply/${it.place}", it.agentLabel.unlessHidden(observed), it.target)) }
            before.heldChanges?.let { known -> heldChanges.filter { it.key !in known } }
                ?.forEach { add(Notice.HeldChange("root/${it.key}", it.orgLabel.unlessHidden(observed))) }
            // A silence is news while it was not told, and its end only after it was.
            teamNodes?.filter { it.isBack == (it.key in before.teamNodes) }?.forEach { add(it.notice(observed)) }
        }
    }
    val next = Told(
        account = observed.account,
        requests = requests.map { it.key }.toSet(),
        devices = devices?.map { it.id }?.toSet() ?: before?.devices.orEmpty(),
        replies = replies?.associate { it.place to it.unread } ?: before?.replies.orEmpty(),
        heldChanges = heldChanges.map { it.key }.toSet(),
        teamNodes = teamNodes?.filter { !it.isBack }?.map { it.key }?.toSet() ?: before?.teamNodes.orEmpty(),
    )
    return Plan(notices, next)
}

/** One tag for the node, so that the notice that it answers again replaces the one that it was silent. */
private fun ObservedTeamNode.notice(observed: Observed) = Notice.TeamNode("team-node/$place", label.unlessHidden(observed) ?: "$org/$team", teams, isBack)

private fun String.unlessHidden(observed: Observed): String? = if (observed.hidesTitles) null else this
