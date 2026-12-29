package agency.android.app.notices

import agency.android.client.inbox.RequestKey
import agency.android.client.reading.Reading
import agency.android.client.talk.ConversationKey
import agency.android.inbox.InboxEntry
import agency.android.inbox.InboxReading
import agency.android.inbox.snapshotSoFar

/** What the host screen does for a tapped notice, once it can. */
internal sealed interface NoticeOpening {
    /** The screen is still reading: ask again when it has read. */
    data object Wait : NoticeOpening
    /** There is nothing to open: this account is offered no talking. The person stays where they are. */
    data object Nothing : NoticeOpening
    /** The inbox does not hold the request: it shows, and says why. */
    data class Missing(val target: NoticeTarget.Request) : NoticeOpening
    data class Request(val entry: InboxEntry) : NoticeOpening
    data class Conversation(val key: ConversationKey) : NoticeOpening
    data object Devices : NoticeOpening
    data object HeldChanges : NoticeOpening
    data object Inbox : NoticeOpening
}

/**
 * Where a tapped notice goes. A request is looked up among the entries the inbox shows now, so that one that has been decided since, or that this account is not shown, is
 * said to be missing; a conversation opens only where talking is offered. [entries] is null when the inbox has not been read.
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
            ?.let { NoticeOpening.Request(it) } ?: NoticeOpening.Missing(target)
    else -> NoticeOpening.Nothing
}

/** Whether the inbox as read holds the request a notice names. */
internal fun InboxReading.lists(target: NoticeTarget.Request): Boolean =
    snapshotSoFar()?.requests.orEmpty().any { it.key == RequestKey(target.org, target.team, target.request) }

/**
 * The key of the sentence for a request a notice named that the inbox does not hold; none when there is no such request, once the inbox holds it, and while the inbox is being
 * read. A team that could not be read, or a whole inbox that could not be, may still hold it.
 */
internal fun missingRequestKey(target: NoticeTarget.Request?, read: InboxReading): String? = when {
    target == null || read is Reading.Loading || read.lists(target) -> null
    read is Reading.Complete && read.refreshFailed == null -> "detail.missing"
    else -> "detail.missingUnread"
}
