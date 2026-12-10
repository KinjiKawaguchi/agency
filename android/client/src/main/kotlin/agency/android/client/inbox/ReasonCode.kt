package agency.android.client.inbox

/**
 * Why a node could not read another node, as a code of the closed list in `docs/protocol.md` ("Reason codes"). A node writes it next to the sentence it wrote about the same failure;
 * the app says a code it knows in its own words and draws none of the node's text then. A code the app does not know, which a newer node writes, is [UNKNOWN].
 */
enum class ReasonCode(val wire: String) {
    COULD_NOT_REACH("couldNotReach"),
    REFUSED("refused"),
    NOT_SERVED("notServed"),
    BAD_ANSWER("badAnswer"),
    NOT_ASKED("notAsked"),
    UNKNOWN("unknown");

    companion object {
        /** `null` when the node gave none (an older node); [UNKNOWN] for a code this app does not know. */
        fun read(given: String?): ReasonCode? =
            given?.let { code -> entries.firstOrNull { it != UNKNOWN && it.wire == code } ?: UNKNOWN }
    }
}
