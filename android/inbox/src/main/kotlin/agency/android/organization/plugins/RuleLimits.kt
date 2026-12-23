package agency.android.organization.plugins

import agency.android.client.organization.plugins.*
import agency.android.organization.OrganizationWords
import agency.android.organization.goal.durationSeconds
import java.math.BigDecimal
import java.math.RoundingMode

/**
 * A rule of the unit's own panel and the field of its limit. [own] is the limit the owner set, never the one in force, which may be the rule's default and would become the owner's
 * by being sent. [opened] is what the field held when the sheet opened.
 */
internal data class LimitField(val rule: PanelRule, val own: String?, val opened: String)

/** What a field's text stands for. */
internal sealed interface TypedLimit {
    /** Nothing typed: the rule has no limit of the owner's. */
    data object None : TypedLimit
    data class Value(val limit: String) : TypedLimit
    /** A text the node would not take, with the words that say why. */
    data class Problem(val key: String) : TypedLimit
}

private val NUMBER = Regex("([0-9]+)(?:\\.([0-9]+))?")
private val DAY = BigDecimal(86_400)
private val HOUR = BigDecimal(3_600)
private val MINUTE = BigDecimal(60)

/** The rules whose limit the sheet can set, in the node's order: not one of a kind or a unit this app does not know, whose limit is sent back as it was held. */
internal fun limitFields(rules: List<PanelRule>, held: HeldAttachment, words: OrganizationWords): List<LimitField> =
    rules.filter { it.kind != RuleKind.OTHER && it.unit != RuleUnit.OTHER }.map { rule ->
        val own = held.limits.firstOrNull { it.rule == rule.rule }?.limit
        LimitField(rule, own, own?.let { fieldText(rule.unit, it, words) }.orEmpty())
    }

/** A limit the node holds as the field writes it: a duration in days, hours and minutes, which the field reads back, and any other figure as it came. */
internal fun fieldText(unit: RuleUnit, limit: String, words: OrganizationWords): String {
    val total = limit.takeIf { unit == RuleUnit.SECONDS }?.toBigDecimalOrNull() ?: return limit
    val (days, afterDays) = total.divideAndRemainder(DAY)
    val (hours, afterHours) = afterDays.divideAndRemainder(HOUR)
    val minutes = afterHours.divide(MINUTE, 6, RoundingMode.HALF_UP)
    val terms = listOf(days to "day", hours to "hour", minutes to "minute").filter { it.first.signum() != 0 }
    return terms.ifEmpty { listOf(BigDecimal.ZERO to "minute") }
        .joinToString(" ") { (size, name) -> size.stripTrailingZeros().toPlainString() + words.text("duration.$name") }
}

/** A field left as it was stands for what the node held, byte for byte; any other text is read in the rule's unit. */
internal fun typedLimit(field: LimitField, text: String, words: OrganizationWords): TypedLimit {
    if (text == field.opened) return field.own?.let(TypedLimit::Value) ?: TypedLimit.None
    val typed = text.map(::halfWidth).joinToString("").trim()
    return when {
        typed.isEmpty() -> TypedLimit.None
        field.rule.unit == RuleUnit.SECONDS -> durationSeconds(typed, words)?.takeUnless { it.startsWith("-") }?.let(TypedLimit::Value)
            ?: TypedLimit.Problem("goal.edit.valueDuration")
        else -> figure(typed, field.rule.unit)
    }
}

private fun figure(typed: String, unit: RuleUnit): TypedLimit {
    val (whole, fraction) = NUMBER.matchEntire(typed)?.destructured ?: return TypedLimit.Problem("plugins.limits.problems.notANumber")
    if (unit == RuleUnit.COUNT && fraction.isNotEmpty()) return TypedLimit.Problem("plugins.limits.problems.notWhole")
    if (whole.length > 15 || fraction.length > 6) return TypedLimit.Problem("plugins.limits.problems.outOfRange")
    val digits = whole.trimStart('0').ifEmpty { "0" }
    val tail = fraction.trimEnd('0')
    return TypedLimit.Value(if (tail.isEmpty()) digits else "$digits.$tail")
}

/** The digits and the point as a Japanese keyboard types them, as the plain ones. */
private fun halfWidth(typed: Char): Char = when (typed) {
    in '０'..'９' -> '0' + (typed - '０')
    '．' -> '.'
    else -> typed
}

/**
 * The limits to send: those held keep their place, each replaced by what its field says (and dropped where the field is empty), one of a rule without a field stays as held, and one
 * typed for a rule that had none comes last.
 */
internal fun limitsToSend(held: List<PluginLimit>, typed: Map<String, TypedLimit>): List<PluginLimit> {
    val kept = held.mapNotNull { one ->
        when (val now = typed[one.rule]) {
            is TypedLimit.Value -> PluginLimit(one.rule, now.limit)
            TypedLimit.None -> null
            is TypedLimit.Problem, null -> one
        }
    }
    val heldRules = held.map { it.rule }.toSet()
    return kept + typed.filterKeys { it !in heldRules }.mapNotNull { (rule, now) -> (now as? TypedLimit.Value)?.let { PluginLimit(rule, it.limit) } }
}
