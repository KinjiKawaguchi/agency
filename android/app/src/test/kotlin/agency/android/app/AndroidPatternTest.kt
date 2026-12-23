package agency.android.app

import agency.android.app.patterns.writtenPatterns
import java.io.File
import java.util.regex.Pattern
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** What may hold a closing brace: a property or code point (`\p{..}`, `\x{..}`), any other escape, a class (`[^{}]`), a quantifier (`{2}`, `{1,}`, `{1,9}`). */
private val MAY_CLOSE = Regex("""\\[pPxN]\{[^}]*\}|\\.|\[(?:\\.|[^\]\\])*\]|\{\d+(,\d*)?\}""")

private fun hasBareBrace(pattern: String): Boolean = '}' in MAY_CLOSE.replace(pattern, "")

private val INLINE_FLAGS = Regex("""\(\?([a-zA-Z-]+)[:)]""")
private val ESCAPE = Regex("""\\.""")

/** Android's patterns have the inline flags `i`, `m`, `s`, `w` and `x`, and throw at another, such as the JVM's `U`. */
private fun hasUnknownFlag(pattern: String): Boolean =
    INLINE_FLAGS.findAll(ESCAPE.replace(pattern, "")).any { found -> found.groupValues[1].any { it !in "imswx-" } }

private fun isRefused(pattern: String): Boolean = hasBareBrace(pattern) || hasUnknownFlag(pattern)

/**
 * The tests run on the JVM, whose patterns take a `}` that closes nothing and the flag `U`. Android's take neither: they throw when the pattern is compiled, so the app
 * closes on a device where the JVM's tests pass. This finds those two in the patterns written in the main sources before a device does; the emulator check compiles
 * the same patterns with Android's own `Pattern` (`WrittenPatternsTest`).
 */
class AndroidPatternTest {
    private val patterns = writtenPatterns(
        listOf("app", "inbox", "client").flatMap { module ->
            File("../$module/src/main").walk().filter { it.extension == "kt" }.map { it.path to it.readText() }.toList()
        }.toMap(),
    )

    @Test fun noPatternOfTheMainSourcesIsOneAndroidRefuses() {
        // The reading still finds them: without this an empty list would pass.
        assertTrue("only ${patterns.size} patterns were read", patterns.size > 20)
        assertEquals(emptyList<Any>(), patterns.filter { isRefused(it.pattern) })
    }

    // A pattern read wrong would fail on the device for the reading's fault, so it is found here first.
    @Test fun everyPatternReadCompiles() {
        assertEquals(emptyList<Any>(), patterns.filter { runCatching { Pattern.compile(it.pattern) }.isFailure })
    }

    @Test fun aFlagAndroidDoesNotHaveIsFound() {
        for (pattern in listOf("""(?U)\s+""", "(?d)a", "(?iU:x)", "a(?-U)")) assertTrue(pattern, hasUnknownFlag(pattern))
        for (pattern in listOf("(?i)a", "(?:a)", "(?<name>a)", "(?=a)", """\(?U\)""")) assertTrue(pattern, !hasUnknownFlag(pattern))
    }

    @Test fun aBraceIsBareUnlessSomethingThatMayHoldItDoes() {
        for (pattern in listOf("""\{(a|b)}""", "a}", """\\}""", "x{a}")) assertTrue(pattern, hasBareBrace(pattern))
        for (pattern in listOf("""\{(a|b)\}""", "[0-9]{1,6}", "a{2}b{3,}", "[^{}]", """\p{L}+""")) assertTrue(pattern, !hasBareBrace(pattern))
    }
}
