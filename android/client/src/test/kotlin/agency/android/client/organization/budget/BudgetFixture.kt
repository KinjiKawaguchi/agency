package agency.android.client.organization.budget

import agency.android.client.inbox.*
import agency.android.client.node.*
import java.io.File

internal fun sample(name: String): String = File(System.getProperty("agency.fixtures"), "../$name").readText()

/** A home node that answers every path with [body] and [status], and records what was asked. */
internal class BudgetFixture(guest: Boolean = false, capabilities: Set<String> = setOf("budget", "unitBudgets")) {
    val paths = mutableListOf<String>()
    var status = 200
    var body = ""
    var offline = false
    val client = BudgetClient(capabilities,
        Me(Account("alice", "Alice"), listOf(Org("acme", "Acme", listOf(Team("app", "App"))), Org("lab", "Lab", emptyList())), emptyList(), guest)) {
        paths += it
        if (offline) throw NodeFailure(Failure.TRANSPORT)
        NodeResponse(status, body)
    }
}
