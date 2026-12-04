package agency.android.app.talk.storage

/** Home-wide opaque identities and revision; never retain or log authored text here. */
internal class HomeContents(ids: Set<String>, val revision: String) {
    val ids: Set<String> = ids.toSet()
    override fun toString(): String = "HomeContents"
}

internal class TalkHomeSnapshot(val messages: HomeContents?, val drafts: HomeContents?) {
    val revision: String? = if (messages?.revision == "" && drafts?.revision == "") null
        else "${messages?.revision ?: "unknown"}|${drafts?.revision ?: "unknown"}"
    override fun toString(): String = "TalkHomeSnapshot"
    companion object {
        fun empty() = TalkHomeSnapshot(HomeContents(emptySet(), ""), HomeContents(emptySet(), ""))
    }
}
