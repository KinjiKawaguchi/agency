package agency.android.app.desk

/** Approved Android-only consequences; there is no matching web disconnect operation. */
internal object DisconnectTalkWords {
    val ja = listOf("ホームノードを変更", "決定を破棄してホームノードを変更", "メッセージを破棄してホームノードを変更",
        "決定とメッセージを破棄してホームノードを変更", "下書きを破棄してホームノードを変更",
        "決定と下書きを破棄してホームノードを変更", "メッセージと下書きを破棄してホームノードを変更",
        "決定、メッセージ、下書きを破棄してホームノードを変更")
    val en = listOf("Change home node", "Discard decisions and change home node", "Discard messages and change home node",
        "Discard decisions and messages and change home node", "Discard drafts and change home node",
        "Discard decisions and drafts and change home node", "Discard messages and drafts and change home node",
        "Discard decisions, messages and drafts and change home node")
    fun message(ja: Boolean, count: Int?) = if (ja) {
        (if (count == null) "このホームノードあてに、このアプリに残したメッセージを読めませんでした。件数は分かりません。"
        else "このホームノードあてに、このアプリに残したメッセージが $count 件あります。") +
            "ホームノードを変更すると破棄し、このアプリからはこれ以上送りません。ホームノードがすでに受け取ったメッセージは、取り消せません。"
    } else {
        (if (count == null) "The messages kept in this app for this home node could not be read. The number is not known. "
        else "This app keeps $count ${if (count == 1) "message" else "messages"} for this home node. ") +
            "Changing the home node discards them, and this app will not send them again. Messages the home node has already taken cannot be recalled."
    }
    fun drafts(ja: Boolean) = if (ja) "このホームノードの下書きも、このアプリから消えます。"
        else "Drafts for this home node are also removed from this app."
}
