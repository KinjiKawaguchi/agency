package agency.android.app.patterns

import org.junit.Assert.assertEquals
import org.junit.Test

/** What the device is given to compile is what the app compiles: constants put in, escapes read. */
class WrittenPatternsReadingTest {
    private fun read(vararg sources: Pair<String, String>): List<String> = writtenPatterns(mapOf(*sources)).map { it.pattern }

    @Test fun eachWayAPatternIsWrittenIsRead() {
        val source = """
            val a = Regex("a+")
            val b = form("b+")
            val c = Pattern.compile("c+")
            const val TEAM_PATTERN = "d+"
            val e = Regex(
                "e+")
            val f = Regex(TEAM_PATTERN)
            val g = Regex.escape(words)
        """
        assertEquals(listOf("a+", "b+", "c+", "d+", "e+"), read("A.kt" to source))
    }

    @Test fun escapesAreReadAsKotlinReadsThem() {
        assertEquals(listOf("\\{a\\}\t\"$\u00a0"), read("A.kt" to "Regex(\"\\\\{a\\\\}\\t\\\"\\$\\u00a0\")"))
        assertEquals(listOf("""a\.b"""), read("A.kt" to "Regex(\"\"\"a\\.b\"\"\")"))
    }

    @Test fun aTemplateTakesTheConstantItNames() {
        val constants = "const val ID = \"[a-z]{1,\$MOST}\"\nconst val MOST = 2_0\n"
        assertEquals(listOf("/[a-z]{1,20}/x"), read("A.kt" to "Regex(\"/\$ID/\${NAME}\")\nprivate val NAME = \"x\"", "B.kt" to constants))
    }

    @Test fun theConstantOfTheSameFileComesFirstAndANameOfSeveralFilesIsNotShared() {
        val patterns = read("A.kt" to "val N = \"a\"\nRegex(\"\$N\")", "B.kt" to "val N = \"b\"\nRegex(\"\$N\")", "C.kt" to "Regex(\"\$N\")")
        assertEquals(listOf("a", "b", "1"), patterns)
    }

    @Test fun whatOnlyTheRunningAppHasStandsAsOne() {
        assertEquals(listOf("1[ ]*1"), read("A.kt" to "Regex(\"\${term(words.text(\"}\"), '}')}[ ]*\$unit\")"))
        assertEquals(listOf("1"), read("A.kt" to "val a = \"\$a\"\nRegex(\"\$a\")"))
    }

    @Test fun aPatternSaysWhereItIsWritten() {
        assertEquals(listOf("A.kt:2"), writtenPatterns(mapOf("A.kt" to "\nRegex(\"a\")")).map { it.place })
    }
}
