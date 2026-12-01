package agency.android.client.inbox

/** The exact node-supplied answer/judge target. Never trim or reconstruct it. */
fun validDecisionTarget(target: String): Boolean =
    target.length in 1..120 && target.all {
        it in 'A'..'Z' || it in 'a'..'z' || it in '0'..'9' || it in "._#-"
    }

/** The most characters (code points) the node takes in a decision's text; an envelope with more is refused (400) however often it is sent. */
const val MAX_DECISION_TEXT = 4000
