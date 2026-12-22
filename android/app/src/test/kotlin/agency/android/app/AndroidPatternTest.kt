package agency.android.app

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private val WRITTEN_PATTERN = Regex("""(?:\bRegex\(|\bform\(|PATTERN\s*=)\s*"((?:\\.|[^"\\])*)"""")
private val TEMPLATE = Regex("""\$\{[^}]*\}|\$[A-Za-z_]\w*""")

/** What may hold a closing brace: a property or code point (`\p{..}`, `\x{..}`), any other escape, a class (`[^{}]`), a quantifier (`{2}`, `{1,}`, `{1,9}`). */
private val MAY_CLOSE = Regex("""\\[pPxN]\{[^}]*\}|\\.|\[(?:\\.|[^\]\\])*\]|\{\d+(,\d*)?\}""")

/** The pattern a Kotlin literal writes, with what its templates put in left out. */
private fun written(literal: String): String =
    TEMPLATE.replace(literal, "").replace(Regex("""\\([\\"$])""")) { it.groupValues[1] }

private fun hasBareBrace(pattern: String): Boolean = '}' in MAY_CLOSE.replace(pattern, "")

/**
 * The tests run on the JVM, whose patterns take a `}` that closes nothing. Android's do not: they throw when the pattern is compiled, so the app closes on a device
 * where the JVM's tests pass. This reads the patterns written out in the main sources: the text given to `Regex(` or `form(`, and a constant named `..PATTERN`.
 */
class AndroidPatternTest {
    @Test fun noPatternOfTheMainSourcesHasABraceThatAndroidRefuses() {
        val patterns = listOf("app", "inbox", "client").flatMap { module ->
            File("../$module/src/main").walk().filter { it.extension == "kt" }.flatMap { file ->
                WRITTEN_PATTERN.findAll(file.readText()).map { file.name to written(it.groupValues[1]) }
            }.toList()
        }
        // The reading still finds them: without this an empty list would pass.
        assertTrue("only ${patterns.size} patterns were read", patterns.size > 20)
        assertEquals(emptyList<Pair<String, String>>(), patterns.filter { hasBareBrace(it.second) })
    }

    @Test fun aBraceIsBareUnlessSomethingThatMayHoldItDoes() {
        for (pattern in listOf("""\{(a|b)}""", "a}", """\\}""", "x{a}")) assertTrue(pattern, hasBareBrace(pattern))
        for (pattern in listOf("""\{(a|b)\}""", "[0-9]{1,6}", "a{2}b{3,}", "[^{}]", """\p{L}+""")) assertTrue(pattern, !hasBareBrace(pattern))
    }
}
