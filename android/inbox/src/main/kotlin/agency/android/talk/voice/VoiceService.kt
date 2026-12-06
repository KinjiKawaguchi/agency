package agency.android.talk.voice

import agency.android.client.text.shownLabel
import agency.android.talk.TalkWords

/** Identity comes from Android; the optional app label is untrusted presentation text. */
data class VoiceService(val packageName: String, val label: String? = null) {
    init { require(validPackage(packageName)) }
    fun shownName(): String? = label?.let { shownLabel(prefix(it, 512)).trim() }
        ?.takeIf(String::isNotEmpty)?.let { prefix(it, 80) }
    companion object {
        fun validPackage(value: String): Boolean = value.length in 1..255 &&
            value.matches(Regex("[A-Za-z][A-Za-z0-9_]*(?:\\.[A-Za-z][A-Za-z0-9_]*)*"))
        private fun prefix(value: String, count: Int): String =
            value.substring(0, value.offsetByCodePoints(0, minOf(count, value.codePointCount(0, value.length))))
    }
}

fun voiceServiceWords(words: TalkWords, key: String, service: VoiceService?): String {
    val name = service?.shownName()
    return if (name == null) words.text(key) else words.text("${key}Named", "app" to name)
}
