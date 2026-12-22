package agency.android.app.notices

import agency.android.client.talk.ConversationKey
import agency.android.inbox.InboxEntry

/** What the host screen does for a tapped notice, once it can. */
internal sealed interface NoticeOpening {
    /** The screen is still reading: ask again when it has read. */
    data object Wait : NoticeOpening
    /** There is nothing to open: the request is no longer there, or this account is offered no talking. The person stays where they are. */
    data object Nothing : NoticeOpening
    data class Request(val entry: InboxEntry) : NoticeOpening
    data class Conversation(val key: ConversationKey) : NoticeOpening
    data object Devices : NoticeOpening
    data object HeldChanges : NoticeOpening
    data object Inbox : NoticeOpening
}

/**
 * Where a tapped notice goes. A request is looked up among the entries the inbox shows now, so that one that has been decided since, or that this account is not shown, opens
 * nothing; a conversation opens only where talking is offered. [entries] is null when the inbox has not been read.
 */
internal fun noticeOpening(target: NoticeTarget, entries: List<InboxEntry>?, canTalk: Boolean, isReading: Boolean): NoticeOpening = when {
    isReading -> NoticeOpening.Wait
    target is NoticeTarget.Devices -> NoticeOpening.Devices
    target is NoticeTarget.HeldChanges -> NoticeOpening.HeldChanges
    target is NoticeTarget.Inbox -> NoticeOpening.Inbox
    target is NoticeTarget.Conversation ->
        if (canTalk) NoticeOpening.Conversation(ConversationKey(target.org, target.team, target.talkWith)) else NoticeOpening.Nothing
    target is NoticeTarget.Request ->
        entries?.firstOrNull { it.org == target.org && it.team == target.team && it.request?.id == target.request }
            ?.let { NoticeOpening.Request(it) } ?: NoticeOpening.Nothing
    else -> NoticeOpening.Nothing
}
