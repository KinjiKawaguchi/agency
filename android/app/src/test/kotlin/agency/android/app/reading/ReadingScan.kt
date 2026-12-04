package agency.android.app.reading

import java.io.File

/** What the scan finds on a line of a source. */
internal data class Finding(val line: Int, val what: String)

/**
 * The plain text work behind `ReadingGuardTest`: it reads declarations and uses, not the language, the way the web's rule
 * (`web/src/reading/readingRule.ts`) and the Apple guard do. Comments and the contents of strings are blanked first, so a
 * word in either is no finding.
 */
internal object ReadingScan {
    /** The Boolean names a store gives the state of a read it holds its own way. */
    private val FLAGS = listOf(
        "reading", "isReading", "loading", "isLoading", "loaded", "isLoaded",
        "checking", "isChecking", "answered", "hasAnswered",
    )
    private val CASE = Regex("""\b(?:data\s+)?object\s+(Loading|Checking)\s*:""")
    private val FLAG = Regex("""\b(?:val|var)\s+(${FLAGS.joinToString("|")})\s*(?::\s*Boolean\b|=\s*(?:true|false)\b)""")
    private val COUNT_OF_PART =
        Regex("""\breadSoFar\s*\??\.\s*(size|count|isEmpty|isNotEmpty|isNullOrEmpty|none|any|lastIndex|ifEmpty)\b""")

    /** The modules whose screens read the node, from `android/`. */
    val MODULES = listOf("app", "inbox", "client")

    /** Where the reading type is: the one place that may hold a read its own way. */
    const val READING_PLACE = "client/src/main/kotlin/agency/android/client/reading/"

    /** A read held in a state of a store's own: a `Loading` or `Checking` case of a sealed type, or a Boolean that says it. */
    fun ownStates(source: String): List<Finding> =
        findings(source, CASE) { "a case ${it.groupValues[1]}" } + findings(source, FLAG) { "a flag ${it.groupValues[1]}" }

    /** A count or an empty line drawn from `readSoFar`, the part of a read that is not the whole. */
    fun countsOfPart(source: String): List<Finding> = findings(source, COUNT_OF_PART) { "readSoFar.${it.groupValues[1]}" }

    /** Every Kotlin file of the main sources of [MODULES] under `android`, by its path from there, but the reading type's. */
    fun sources(android: File): Map<String, String> = MODULES
        .flatMap { module -> File(android, "$module/src/main").walkTopDown().filter { it.isFile && it.extension == "kt" }.toList() }
        .associate { it.relativeTo(android).invariantSeparatorsPath to it.readText() }
        .filterKeys { !it.startsWith(READING_PLACE) }

    private fun findings(source: String, pattern: Regex, what: (MatchResult) -> String): List<Finding> {
        val code = code(source)
        return pattern.findAll(code).map { Finding(code.substring(0, it.range.first).count { c -> c == '\n' } + 1, what(it)) }.toList()
    }

    /**
     * [source] with its comments, its characters and the text of its strings blanked, its line breaks kept. A string's
     * templates (`${'$'}{…}`, `${'$'}name`) are code and stay.
     */
    fun code(source: String): String {
        val out = StringBuilder(source.length)
        copyCode(source, 0, out, isTemplate = false)
        return out.toString()
    }

    /** Copies code from [from], up to the end or, in a template, through the `}` that closes it; answers where it stopped. */
    private fun copyCode(source: String, from: Int, out: StringBuilder, isTemplate: Boolean): Int {
        var at = from
        var depth = 0
        while (at < source.length) {
            val char = source[at]
            at = when {
                source.startsWith("//", at) -> blank(source, at, lineEnd(source, at), out)
                source.startsWith("/*", at) -> blank(source, at, blockCommentEnd(source, at), out)
                source.startsWith("\"\"\"", at) -> copyString(source, blank(source, at, at + 3, out), "\"\"\"", out)
                char == '"' -> copyString(source, blank(source, at, at + 1, out), "\"", out)
                char == '\'' -> blank(source, at, characterEnd(source, at), out)
                isTemplate && char == '}' && depth == 0 -> return blank(source, at, at + 1, out)
                else -> {
                    if (isTemplate && char == '{') depth += 1
                    if (isTemplate && char == '}') depth -= 1
                    out.append(char)
                    at + 1
                }
            }
        }
        return at
    }

    /** Copies a string from past its opening quote through [close]: its text blanked, its templates as code. */
    private fun copyString(source: String, from: Int, close: String, out: StringBuilder): Int {
        val isRaw = close.length == 3
        var at = from
        while (at < source.length) {
            at = when {
                source.startsWith(close, at) -> return blank(source, at, at + close.length, out)
                !isRaw && source[at] == '\n' -> return at
                !isRaw && source[at] == '\\' -> blank(source, at, minOf(at + 2, source.length), out)
                source.startsWith("${'$'}{", at) -> copyCode(source, blank(source, at, at + 2, out), out, isTemplate = true)
                source[at] == '$' && source.getOrNull(at + 1)?.let { it.isLetter() || it == '_' } == true -> {
                    val end = (at + 1 until source.length).firstOrNull { !source[it].isLetterOrDigit() && source[it] != '_' } ?: source.length
                    out.append(' ').append(source, at + 1, end)
                    end
                }
                else -> blank(source, at, at + 1, out)
            }
        }
        return at
    }

    /** Appends [source] from [from] to [to] as blanks, its line breaks kept; answers [to]. */
    private fun blank(source: String, from: Int, to: Int, out: StringBuilder): Int {
        (from until to).forEach { out.append(if (source[it] == '\n') '\n' else ' ') }
        return to
    }

    private fun lineEnd(source: String, from: Int): Int = source.indexOf('\n', from).let { if (it < 0) source.length else it }

    /** Kotlin's block comments nest. */
    private fun blockCommentEnd(source: String, from: Int): Int {
        var depth = 0
        var at = from
        while (at < source.length) {
            when {
                source.startsWith("/*", at) -> { depth += 1; at += 2 }
                source.startsWith("*/", at) -> { depth -= 1; at += 2; if (depth == 0) return at }
                else -> at += 1
            }
        }
        return source.length
    }

    private fun characterEnd(source: String, from: Int): Int {
        var at = from + 1
        while (at < source.length && source[at] != '\'' && source[at] != '\n') at += if (source[at] == '\\') 2 else 1
        return minOf(at + 1, source.length)
    }
}
