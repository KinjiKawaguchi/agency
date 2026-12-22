package agency.android.app.notices

import android.content.Intent

/**
 * What a tap on a notice opens: the conversation of an agent, a request that waits, the page of the devices that ask to be added, the list of the changes held for the owner's
 * signature, or the inbox for a notice that is of no one thing in the app.
 */
internal sealed interface NoticeTarget {
    data class Conversation(val org: String, val team: String, val talkWith: String) : NoticeTarget
    data class Request(val org: String, val team: String, val request: String) : NoticeTarget
    data object Devices : NoticeTarget
    data object HeldChanges : NoticeTarget
    data object Inbox : NoticeTarget
}

private const val KIND = "notice-kind"
private const val FIRST = "notice-org"
private const val SECOND = "notice-team"
private const val THIRD = "notice-id"

/** The target as the extras of the intent that a notification carries, one string for each part, so that no part is cut out of a joined one. */
internal fun NoticeTarget.extras(): Map<String, String> = when (this) {
    is NoticeTarget.Conversation -> mapOf(KIND to "conversation", FIRST to org, SECOND to team, THIRD to talkWith)
    is NoticeTarget.Request -> mapOf(KIND to "request", FIRST to org, SECOND to team, THIRD to request)
    NoticeTarget.Devices -> mapOf(KIND to "devices")
    NoticeTarget.HeldChanges -> mapOf(KIND to "held-changes")
    NoticeTarget.Inbox -> mapOf(KIND to "inbox")
}

/** The target an extra of strings names, or null for any kind that is not one of these or a part that is missing or empty: an intent from elsewhere opens nothing. */
internal fun noticeTargetOf(extra: (String) -> String?): NoticeTarget? {
    fun part(name: String): String? = extra(name)?.takeIf { it.isNotEmpty() }
    return when (extra(KIND)) {
        "conversation" -> NoticeTarget.Conversation(part(FIRST) ?: return null, part(SECOND) ?: return null, part(THIRD) ?: return null)
        "request" -> NoticeTarget.Request(part(FIRST) ?: return null, part(SECOND) ?: return null, part(THIRD) ?: return null)
        "devices" -> NoticeTarget.Devices
        "held-changes" -> NoticeTarget.HeldChanges
        "inbox" -> NoticeTarget.Inbox
        else -> null
    }
}

internal fun Intent.withTarget(target: NoticeTarget): Intent = apply { target.extras().forEach { (name, value) -> putExtra(name, value) } }

internal fun Intent.noticeTarget(): NoticeTarget? = noticeTargetOf { getStringExtra(it) }

/** The target of the tap that started an activity: none for one that is started again from its saved state, whose intent is the one it was first started with and is not a tap again. */
internal fun Intent.launchedNoticeTarget(isRestored: Boolean): NoticeTarget? = if (isRestored) null else noticeTarget()
