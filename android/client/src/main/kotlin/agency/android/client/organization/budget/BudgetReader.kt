package agency.android.client.organization.budget

import agency.android.client.node.*
import kotlinx.serialization.json.*

internal fun readUnitBudgets(body: String, org: String): UnitBudgets {
    val raw = decode<JsonObject>(body)
    requireNode(raw.text("org") == org)
    raw.timestamp("generatedAt")
    val total = raw["total"].budgetObject()
    requireNode(listOf("unit", "givenUsd", "exceeded").none { it in total })
    val units = raw.list("units").map { readUnit(it.budgetObject()) }.distinctByBudget { it.unit }
    return UnitBudgets(org, raw.date("weekStart"), readAmount(total, unit = true), units)
}

private fun readUnit(raw: JsonObject): UnitBudget {
    val id = raw.text("unit")
    requireNode(runCatching { pathId(id) }.getOrNull() == id)
    val amount = readAmount(raw, unit = true)
    val given = raw.optionalCount("givenUsd")
    val exceeded = raw.flag("exceeded")
    requireNode(exceeded == (amount.cap != null && given != null && given > amount.cap))
    return UnitBudget(id, amount, given, exceeded)
}

internal fun readTeamBudget(body: String): TeamBudget {
    val raw = decode<JsonObject>(body)
    readAmount(raw["org"].budgetObject(), unit = false)
    return TeamBudget(raw.date("weekStart"), readAmount(raw["team"].budgetObject(), unit = false))
}

private fun readAmount(raw: JsonObject, unit: Boolean): BudgetAmount {
    val cap = raw.optionalCount("capUsd")
    val state = if ("state" in raw) raw.text("state").also { requireNode(it in setOf("ok", "warning", "over")) } else null
    requireNode(if (unit) (cap == null) == (state == null) else state != null)
    return BudgetAmount(raw.number("spentUsd"), cap, state, raw.flag("partial"))
}
