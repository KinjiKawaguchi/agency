package agency.android.client.organization.budget

import agency.android.client.node.*
import kotlinx.serialization.json.*

/** Read only the budget fields of progress. Node failure reasons never become screen words. */
internal fun readBudgetFunding(body: String): BudgetFunding {
    val raw = decode<JsonObject>(body)
    val nodes = raw["funding"].budgetObject().list("nodes").map { readNode(it.budgetObject()) }
        .distinctByBudget { it.origin }
    requireNode(nodes.count { it.isHome } == 1)
    val thresholds = raw.list("thresholds").map {
        val row = it.budgetObject()
        val threshold = row.count("sevenDayThreshold")
        requireNode(threshold in 1..100)
        row.text("source") to threshold.toInt()
    }.distinctByBudget { it.first }.toMap()
    return BudgetFunding(nodes, thresholds)
}

private fun readNode(raw: JsonObject): FundingNode {
    val node = raw["node"].budgetObject()
    val reading = when (raw.text("state")) {
        "read" -> FundingReading.Read(raw.list("sources").map { readSource(it.budgetObject()) }.distinctByBudget { it.id })
        "notShown" -> FundingReading.NotShown
        "notOffered" -> { raw.text("release"); FundingReading.NotOffered }
        "unreachable" -> { raw.text("reason"); FundingReading.Unreachable }
        else -> invalidBudget()
    }
    return FundingNode(node.text("origin"), node.label("label"), raw.boolean("isHome"), reading)
}

private fun readSource(raw: JsonObject): FundingSource {
    val kind = raw.text("kind")
    requireNode(kind in setOf("subscription", "apiKey"))
    if ("readAt" in raw) raw.timestamp("readAt")
    val windows = raw.list("windows").map { readWindow(it.budgetObject()) }.distinctByBudget { it.name }
    val same = raw.list("sameAs").map { it.budgetObject().let { one -> SameSource(one.text("origin"), one.text("source")) } }
    return FundingSource(raw.text("id"), raw.label("label"), kind, windows, same)
}

private fun readWindow(raw: JsonObject): FundingWindow {
    val name = raw.text("name")
    val hours = when (name) { "sevenDay" -> 168L; "fiveHour" -> 5L; else -> invalidBudget() }
    requireNode(raw.count("lengthHours") == hours)
    val used = raw.count("utilization")
    requireNode(used <= 1000)
    return FundingWindow(name, used.toInt(), raw.timestamp("resetsAt"))
}
