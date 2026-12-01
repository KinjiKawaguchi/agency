package agency.android.client.inbox

/** The exact node-supplied answer/judge target. Never trim or reconstruct it. */
fun validDecisionTarget(target: String): Boolean =
    target.length in 1..120 && target.all {
        it in 'A'..'Z' || it in 'a'..'z' || it in '0'..'9' || it in "._#-"
    }
