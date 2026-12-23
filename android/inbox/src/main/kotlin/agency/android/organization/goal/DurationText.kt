package agency.android.organization.goal

import agency.android.organization.OrganizationWords
import java.math.BigDecimal
import java.math.BigInteger
import java.math.RoundingMode

private const val DAY_SECONDS = 86_400
private const val HOUR_SECONDS = 3_600
private const val MINUTE_SECONDS = 60
private val MICRO = BigInteger.TEN.pow(6)

/** A sum of this many seconds or more is none: the definition holds at most 15 integer digits. */
private val LIMIT = BigInteger.TEN.pow(15).multiply(MICRO)

/** One term of a duration: ASCII digits with an optional fraction, then the unit in the screen's own word (`2日`) or as the plain letter in either case (`2d`, `2D`). */
private fun term(word: String, letter: Char): String =
    "(?:([0-9]+(?:\\.[0-9]+)?)[ \\t]*(?:${Regex.escape(word)}|[${letter.lowercaseChar()}${letter.uppercaseChar()}]))?"

/**
 * A duration as the card writes it (`2d`, `1.5h`, `45m`; in Japanese `2日`, `1.5時間`, `45分`), or its terms together (`1h30m`, `1d 12h`), read as the definition's
 * number of seconds, or none for text that is none: a bare number, a unit twice or out of order, any other word. A `-` or `−` in front makes it negative, as the
 * card shows a span below zero. The web's reader of the same name reads the same cases: `testdata/duration-texts.json` is the table both read.
 */
internal fun durationSeconds(text: String, words: OrganizationWords): String? {
    val written = text.trim(' ', '\t')
    val isNegative = written.startsWith("-") || written.startsWith("\u2212")
    val body = if (isNegative) written.drop(1) else written
    val pattern = Regex("${term(words.text("duration.day"), 'd')}[ \\t]*${term(words.text("duration.hour"), 'h')}[ \\t]*${term(words.text("duration.minute"), 'm')}")
    val groups = pattern.matchEntire(body)?.groupValues ?: return null
    val sizes = listOf(DAY_SECONDS, HOUR_SECONDS, MINUTE_SECONDS)
    val terms = sizes.indices.filter { groups[it + 1].isNotEmpty() }.map { BigDecimal(groups[it + 1]).multiply(BigDecimal(sizes[it])) }
    if (terms.isEmpty()) return null
    val micro = terms.reduce(BigDecimal::add).multiply(BigDecimal(MICRO)).setScale(0, RoundingMode.HALF_UP).toBigIntegerExact()
    if (micro >= LIMIT) return null
    val (whole, fraction) = micro.divideAndRemainder(MICRO)
    val tail = fraction.toString().padStart(6, '0').trimEnd('0')
    val magnitude = if (tail.isEmpty()) whole.toString() else "$whole.$tail"
    return if (isNegative && micro.signum() != 0) "-$magnitude" else magnitude
}
