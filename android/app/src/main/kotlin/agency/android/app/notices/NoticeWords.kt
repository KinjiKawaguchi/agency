package agency.android.app.notices

/**
 * The words of a notice, as the iPhone and the browsers say them (`PUSH_AGENT_REPLIED`, `PUSH_DEVICE_WAITING`, `PUSH_REQUEST_WAITING_HIDDEN`, `PUSH_TEAM_NODE_GONE`, `PUSH_TEAM_NODE_BACK` and their hidden forms), in the
 * app's two languages. A label or a title the node keeps off notifications is not in the text, and the words of a reply never are.
 */
internal class NoticeWords private constructor(private val japanese: Boolean) {
    val channelName: String get() = if (japanese) "通知" else "Notifications"

    /** The channel and the line of the notification that stands while the always-connected mode is on. */
    val alwaysChannelName: String get() = if (japanese) "常時接続" else "Always connected"
    val alwaysTitle: String get() = if (japanese) "常時接続中です" else "Always connected"

    /** The one line of a notice. */
    fun title(notice: Notice): String = when (notice) {
        is Notice.Reply -> notice.agentLabel?.let { if (japanese) "エージェント「$it」が返信しました" else "AI agent “$it” replied" }
            ?: if (japanese) "エージェントが返信しました" else "An AI agent replied"
        is Notice.Request -> if (japanese) "あなたを待っているリクエストがあります" else "A request is waiting for you"
        is Notice.Device -> notice.label?.let { if (japanese) "ブラウザやアプリ「$it」が追加を待っています" else "Device “$it” is waiting to be added" }
            ?: if (japanese) "ブラウザやアプリが追加を待っています" else "A device is waiting to be added"
        is Notice.HeldChange -> notice.orgLabel?.let { if (japanese) "$it の変更が、組織の鍵の署名を待っています" else "A change to $it waits for the root key’s signature" }
            ?: if (japanese) "変更が、組織の鍵の署名を待っています" else "A change waits for the root key’s signature"
        is Notice.TeamNode -> teamNode(notice)
    }

    private fun teamNode(notice: Notice.TeamNode): String = if (japanese) {
        val more = if (notice.teams > 1) "（計 ${notice.teams} チーム）" else ""
        "チーム ${notice.name} のノード$more" + if (notice.isBack) "がまた応答しています" else "が 24 時間応答していません"
    } else {
        val more = if (notice.teams > 1) " (${notice.teams} teams in all)" else ""
        "The node of team ${notice.name}$more " + if (notice.isBack) "answers again" else "has not answered for 24 hours"
    }

    /** A request's team and title, when the node lets them out of the app; the others have nothing under their line. */
    fun body(notice: Notice): String? = when (notice) {
        is Notice.Request -> if (notice.teamLabel != null && notice.title != null) {
            if (japanese) "${notice.teamLabel}: 「${notice.title}」" else "${notice.teamLabel}: “${notice.title}”"
        } else null
        else -> null
    }

    companion object {
        fun forLanguage(language: String) = NoticeWords(language == "ja")
    }
}
