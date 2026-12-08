package agency.android.client.organization.outcomes

import agency.android.client.inbox.*
import agency.android.client.node.*
import java.io.File

/** The shared sample, with made-up figures (`testdata/outcomes.sample.json`). */
internal fun outcomesSample(): String = File(System.getProperty("agency.fixtures"), "../outcomes.sample.json").readText()

/** A home node that answers every path with [body] and [status], and records what was asked. */
internal class OutcomesFixture(guest: Boolean = false) {
    val paths = mutableListOf<String>()
    var status = 200
    var body = outcomesSample()
    var offline = false
    private val viewer = Me(Account("alice", "Alice"), listOf(Org("acme", "Acme", listOf(Team("app", "App"))), Org("lab", "Lab", emptyList())),
        emptyList(), guest)
    val client = OutcomesClient(viewer) {
        paths += it
        if (offline) throw NodeFailure(Failure.TRANSPORT)
        NodeResponse(status, body)
    }
}
