package agency.android.app.patterns

/** A pattern written in a source file, with [place] as `file:line`. */
internal data class WrittenPattern(val place: String, val pattern: String)

/** What is given to `Regex(`, `form(` or `Pattern.compile(`, and a constant named `..PATTERN`, when it is a string literal. */
private val OPENING = Regex("""(?:\bRegex\(|\bform\(|\bPattern\.compile\(|PATTERN\s*=)\s*(?=")""")

/** A value a template may name: a string or a number given to a `val`. */
private val CONSTANT = Regex("""\bval\s+([A-Za-z_]\w*)\s*(?::\s*[A-Za-z]+\s*)?=\s*(?=["0-9])""")
private val NAME = Regex("""[A-Za-z_]\w*""")
private val NUMBER = Regex("""[0-9][0-9_]*""")

/** What stands for a template whose value only the running app has: it is valid in a sequence, in a class and in a quantifier. */
private const val PUT_AT_RUN_TIME = "1"
private const val RAW_QUOTE = "\"\"\""

private class Constant(val path: String, val source: String, val start: Int)

/** Every pattern written in [sources] (path to text), as the app compiles it: with the constants its templates name put in. */
internal fun writtenPatterns(sources: Map<String, String>): List<WrittenPattern> {
    val local = sources.mapValues { (path, text) -> CONSTANT.findAll(text).associate { it.groupValues[1] to Constant(path, text, it.range.last + 1) } }
    // A name of one file only: what another file may import.
    val shared = local.values.flatMap { it.entries }.groupBy({ it.key }, { it.value }).mapNotNull { (name, found) -> found.singleOrNull()?.let { name to it } }.toMap()

    fun value(path: String, name: String, seen: Set<String>): String {
        val constant = local.getValue(path)[name] ?: shared[name]
        if (constant == null || name in seen) return PUT_AT_RUN_TIME
        if (constant.source[constant.start] != '"') return checkNotNull(NUMBER.matchAt(constant.source, constant.start)).value.replace("_", "")
        return literal(constant.source, constant.start) { value(constant.path, it, seen + name) }
    }

    return sources.flatMap { (path, text) ->
        OPENING.findAll(text).map { opening ->
            val start = opening.range.last + 1
            val line = text.take(start).count { it == '\n' } + 1
            WrittenPattern("$path:$line", literal(text, start) { value(path, it, emptySet()) })
        }.toList()
    }
}

/** The text of the string literal that opens at [start], with [put] giving what a template names. */
private fun literal(text: String, start: Int, put: (String) -> String): String {
    val isRaw = text.startsWith(RAW_QUOTE, start)
    val quote = if (isRaw) RAW_QUOTE else "\""
    val written = StringBuilder()
    var at = start + quote.length
    while (at < text.length && !text.startsWith(quote, at)) {
        val name = if (text[at] == '$') NAME.matchAt(text, at + 1)?.value else null
        at = when {
            text[at] == '\\' && !isRaw -> escaped(text, at, written)
            text.startsWith("\${", at) -> {
                val end = closing(text, at + 1)
                val inside = text.substring(at + 2, end)
                written.append(if (NAME.matches(inside)) put(inside) else PUT_AT_RUN_TIME)
                end + 1
            }
            name != null -> {
                written.append(put(name))
                at + 1 + name.length
            }
            else -> {
                written.append(text[at])
                at + 1
            }
        }
    }
    return written.toString()
}

/** Puts in [written] what the escape at [at] stands for, and gives the index after it. */
private fun escaped(text: String, at: Int, written: StringBuilder): Int {
    val escape = text[at + 1]
    if (escape == 'u') {
        written.append(text.substring(at + 2, at + 6).toInt(16).toChar())
        return at + 6
    }
    written.append(
        when (escape) {
            't' -> '\t'
            'n' -> '\n'
            'r' -> '\r'
            'b' -> '\b'
            else -> escape
        },
    )
    return at + 2
}

/** The index of the brace that closes the one at [open], past the literals inside. */
private fun closing(text: String, open: Int): Int {
    var depth = 0
    var at = open
    while (at < text.length) {
        when (text[at]) {
            '{' -> depth++
            '}' -> if (--depth == 0) return at
            '"', '\'' -> at = quoteEnd(text, at)
        }
        at++
    }
    error("a template that does not close")
}

private fun quoteEnd(text: String, open: Int): Int {
    var at = open + 1
    while (at < text.length && text[at] != text[open]) at += if (text[at] == '\\') 2 else 1
    return at
}
