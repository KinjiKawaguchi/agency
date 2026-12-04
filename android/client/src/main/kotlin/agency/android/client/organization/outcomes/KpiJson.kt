package agency.android.client.organization.outcomes

import agency.android.client.node.*
import agency.android.client.text.shownLabel
import kotlinx.serialization.json.*
import java.time.LocalDate

internal fun JsonElement?.kpiObject() = this as? JsonObject ?: invalidKpi()
internal fun JsonObject.kpiArray(key: String) = this[key] as? JsonArray ?: invalidKpi()
internal fun JsonObject.kpiText(key: String): String {
    val raw = this[key] as? JsonPrimitive ?: invalidKpi()
    requireNode(raw.isString && raw.content.isNotEmpty())
    return raw.content
}
internal fun JsonObject.kpiOptionalText(key: String): String? =
    if (this[key] == null || this[key] == JsonNull) null else kpiText(key)
internal fun JsonObject.kpiNumber(key: String): Double {
    val raw = this[key] as? JsonPrimitive ?: invalidKpi()
    requireNode(!raw.isString)
    val value = raw.doubleOrNull ?: invalidKpi()
    requireNode(value.isFinite())
    return value
}
internal fun JsonObject.kpiDate(key: String): String = kpiText(key).also { value ->
    requireNode(Regex("[0-9]{4}-[0-9]{2}-[0-9]{2}").matches(value))
    requireNode(runCatching { LocalDate.parse(value).toString() == value }.getOrDefault(false))
}
internal fun readKpi(raw: JsonObject, definition: Boolean): KpiInfo {
    val kpi = KpiInfo(raw.kpiText("id"), shownLabel(raw.kpiText("label")), raw.kpiText("kind"),
        raw.kpiText("unit"), raw.kpiOptionalText("goodWhen"), raw.kpiOptionalText("currency"))
    if (definition) {
        requireNode(kpi.kind in setOf("business", "product"))
        requireNode(kpi.unit in setOf("money", "percent", "count", "ratio", "seconds"))
        requireNode(kpi.goodWhen in setOf("higher", "lower"))
        requireNode(if (kpi.unit == "money") kpi.currency?.matches(Regex("[A-Z]{3}")) == true else kpi.currency == null)
    }
    return kpi
}
internal fun invalidKpi(): Nothing = throw NodeFailure(Failure.INVALID_RESPONSE)
