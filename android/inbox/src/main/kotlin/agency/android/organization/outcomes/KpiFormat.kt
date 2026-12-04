package agency.android.organization.outcomes

import agency.android.client.organization.outcomes.KpiInfo
import agency.android.organization.OrganizationWords
import java.math.RoundingMode
import java.text.NumberFormat
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Currency
import java.util.Locale
import kotlin.math.abs
import kotlin.math.floor

internal fun kpiValue(value: Double, kpi: KpiInfo, language: String): String {
    val locale = if (language == "ja") Locale.JAPAN else Locale.US
    val plain = NumberFormat.getNumberInstance(locale).apply { maximumFractionDigits = 2; roundingMode = RoundingMode.HALF_UP }
    return when (kpi.unit) {
        "money" -> kpi.currency?.let { code ->
            runCatching { NumberFormat.getCurrencyInstance(locale).apply {
                currency = Currency.getInstance(code)
                maximumFractionDigits = currency.defaultFractionDigits.takeIf { it >= 0 } ?: 2
                minimumFractionDigits = maximumFractionDigits
                roundingMode = RoundingMode.HALF_UP
            }.format(value) }.getOrElse { "${plain.format(value)} $code" }
        } ?: plain.format(value)
        "percent" -> "${plain.format(value)}%"
        "ratio" -> "${plain.format(value)}×"
        "seconds" -> (if (value < 0) "−" else "") + duration(abs(value), language)
        else -> plain.format(value)
    }
}
private fun duration(seconds: Double, language: String): String {
    val words = OrganizationWords.forLanguage(language)
    val (size, key) = when { seconds < 3600 -> 60.0 to "minute"; seconds < 172800 -> 3600.0 to "hour"; else -> 86400.0 to "day" }
    val value = seconds / size
    val rounded = if (size == 60.0 || value >= 10) floor(value + 0.5) else floor(value * 10 + 0.5) / 10
    return java.math.BigDecimal.valueOf(rounded).stripTrailingZeros().toPlainString() + words.text("duration.$key")
}
internal fun kpiDate(value: String, language: String, short: Boolean = false): String {
    val pattern = if (language == "ja") (if (short) "M月d日" else "uuuu年M月d日") else (if (short) "MMM d" else "MMM d, uuuu")
    return LocalDate.parse(value).format(DateTimeFormatter.ofPattern(pattern, if (language == "ja") Locale.JAPAN else Locale.US))
}
