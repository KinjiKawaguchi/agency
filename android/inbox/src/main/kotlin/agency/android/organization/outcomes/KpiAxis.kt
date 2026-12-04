package agency.android.organization.outcomes

import agency.android.client.organization.outcomes.KpiInfo
import java.math.RoundingMode
import java.text.NumberFormat
import java.util.Locale

/** Compact ticks share the full figure's unit; the selected day always shows the full number. */
internal fun kpiAxis(value: Double, kpi: KpiInfo, language: String): String {
    if (kpi.unit !in setOf("money", "count", "unknown")) return kpiValue(value, kpi, language)
    val scale = if (language == "ja") listOf(1e12 to "兆", 1e8 to "億", 1e4 to "万")
        else listOf(1e12 to "T", 1e9 to "B", 1e6 to "M", 1e3 to "K")
    val (size, suffix) = scale.firstOrNull { kotlin.math.abs(value) >= it.first } ?: return kpiValue(value, kpi, language)
    val number = NumberFormat.getNumberInstance(if (language == "ja") Locale.JAPAN else Locale.US).apply {
        maximumFractionDigits = 1; roundingMode = RoundingMode.HALF_UP
    }.format(value / size)
    if (kpi.unit != "money" || kpi.currency == null) return number + suffix
    val symbol = runCatching { java.util.Currency.getInstance(kpi.currency).getSymbol(if (language == "ja") Locale.JAPAN else Locale.US) }.getOrNull()
    return if (symbol == null) "$number$suffix ${kpi.currency}" else "$symbol$number$suffix"
}
