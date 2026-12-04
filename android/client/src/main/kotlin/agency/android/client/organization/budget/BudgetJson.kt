package agency.android.client.organization.budget

import agency.android.client.node.*
import agency.android.client.organization.state.wireInstant
import agency.android.client.text.shownLabel
import kotlinx.serialization.json.*
import java.time.LocalDate

internal fun JsonElement?.budgetObject() = this as? JsonObject ?: invalidBudget()
internal fun JsonObject.list(key: String) = this[key] as? JsonArray ?: invalidBudget()
internal fun JsonObject.text(key: String): String {
    val raw = this[key] as? JsonPrimitive ?: invalidBudget()
    requireNode(raw.isString && raw.content.isNotEmpty())
    return raw.content
}
internal fun JsonObject.label(key: String) = shownLabel(text(key))
internal fun JsonObject.number(key: String): Double {
    val raw = this[key] as? JsonPrimitive ?: invalidBudget()
    requireNode(!raw.isString)
    val number = raw.doubleOrNull ?: invalidBudget()
    requireNode(number.isFinite() && number >= 0)
    return number
}
internal fun JsonObject.count(key: String): Long {
    val number = number(key)
    requireNode(number <= 9_007_199_254_740_991.0 && number % 1.0 == 0.0)
    return number.toLong()
}
internal fun JsonObject.optionalCount(key: String) = if (key in this) count(key) else null
internal fun JsonObject.boolean(key: String): Boolean {
    val raw = this[key] as? JsonPrimitive ?: invalidBudget()
    requireNode(!raw.isString)
    return raw.booleanOrNull ?: invalidBudget()
}
internal fun JsonObject.flag(key: String): Boolean {
    if (key !in this) return false
    requireNode(boolean(key))
    return true
}
internal fun JsonObject.date(key: String): String {
    val value = text(key)
    requireNode(Regex("[0-9]{4}-[0-9]{2}-[0-9]{2}").matches(value))
    requireNode(runCatching { LocalDate.parse(value).toString() == value }.getOrDefault(false))
    return value
}
internal fun JsonObject.timestamp(key: String): String = text(key).also { requireNode(wireInstant(it) != null) }
internal fun <T> List<T>.distinctByBudget(key: (T) -> Any): List<T> {
    requireNode(map(key).distinct().size == size)
    return this
}
internal fun invalidBudget(): Nothing = throw NodeFailure(Failure.INVALID_RESPONSE)
