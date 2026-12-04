package agency.android.app.reading

import agency.android.client.reading.Reading

import java.io.File
import java.time.LocalDate
import java.time.format.DateTimeParseException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * A client never shows a placeholder for what the node has not answered (CLAUDE.md): a count or an empty line drawn from a
 * read that is loading, partial or unreadable says something false. `Reading` (`:client`, `agency.android.client.reading`)
 * gives a count only of the whole; this guard keeps the screens from going around it. A store that holds a read in a state
 * of its own fails unless [READING_EXCEPTIONS] lists it until a day, and no source draws a count or an empty line from
 * `readSoFar`. It reads the sources of `android/` from the module's own directory, as Gradle runs a module's tests there.
 */
class ReadingGuardTest {
    private val android = File("..").canonicalFile
    private val sources = ReadingScan.sources(android)

    @Test
    fun the_guard_reads_the_screens_of_every_module() {
        ReadingScan.MODULES.forEach { module ->
            assertTrue("no source of $module under $android", sources.keys.any { it.startsWith("$module/src/main/") })
        }
    }

    @Test
    fun every_store_that_holds_a_read_its_own_way_is_an_exception() {
        val excepted = READING_EXCEPTIONS.map { it.file }.toSet()
        val unexcepted = sources
            .mapValues { (_, source) -> ReadingScan.ownStates(source) }
            .filter { (file, found) -> found.isNotEmpty() && file !in excepted }
            .map { (file, found) -> "$file:${found.first().line}: ${found.joinToString { it.what }}" }
        assertEquals("hold the read in Reading (agency.android.client.reading), not in a state of its own", emptyList<String>(), unexcepted)
    }

    @Test
    fun every_exception_names_a_store_that_still_holds_a_read_its_own_way() {
        val stale = READING_EXCEPTIONS
            .filter { ReadingScan.ownStates(sources[it.file] ?: "").isEmpty() }
            .map { "${it.file}: moved or gone, so delete its exception" }
        assertEquals(emptyList<String>(), stale)
    }

    @Test
    fun every_exception_ends_on_a_day_not_past_and_names_an_issue() {
        assertEquals(emptyList<String>(), READING_EXCEPTIONS.mapNotNull { exceptionProblem(it, LocalDate.now()) })
        assertEquals(READING_EXCEPTIONS.size, READING_EXCEPTIONS.map { it.file }.toSet().size)
    }

    @Test
    fun no_screen_draws_a_count_or_an_empty_line_from_what_is_not_the_whole() {
        val drawn = sources.flatMap { (file, source) -> ReadingScan.countsOfPart(source).map { "$file:${it.line}: ${it.what}" } }
        assertEquals("draw a count or an empty line from Reading.Complete (countOf), never from readSoFar", emptyList<String>(), drawn)
    }

    @Test
    fun the_scan_finds_a_read_state_of_a_stores_own() {
        val source = """
            sealed interface InboxRead {
                data object Loading : InboxRead
                object Checking: InboxRead
            }
            data class TalkState(val reading: Boolean = true, val title: String)
            class Store { var hasAnswered = false }
        """.trimIndent()
        assertEquals(
            listOf(Finding(2, "a case Loading"), Finding(3, "a case Checking"), Finding(5, "a flag reading"), Finding(6, "a flag hasAnswered")),
            ReadingScan.ownStates(source),
        )
    }

    @Test
    fun the_scan_finds_nothing_in_comments_strings_namespaces_or_names_that_only_start_the_same() {
        val source = """
            // data object Loading : InboxRead
            /* val reading: Boolean = true /* nested */ var loading = false */
            val words = "data object Loading : InboxRead"
            val more = ${"\"\"\""}val reading: Boolean${"\"\"\""}
            object Loading { const val TITLE = "…" }
            val readingTime: Boolean = false
            val reading: Reading<List<String>, String> = Reading.Loading
            val isLoadingWords = true
        """.trimIndent()
        assertEquals(emptyList<Finding>(), ReadingScan.ownStates(source))
    }

    @Test
    fun the_scan_finds_a_count_or_an_empty_line_drawn_from_what_is_not_the_whole() {
        val source = """
            Text("${'$'}{reading.readSoFar.size} requests")
            if (state.readSoFar.isEmpty()) EmptyLine()
            val n = part?.readSoFar?.count()
            val whole = reading.countOf { it.size }
            // readSoFar.size
            Text("${'$'}readSoFar.size")
        """.trimIndent()
        assertEquals(
            listOf(Finding(1, "readSoFar.size"), Finding(2, "readSoFar.isEmpty"), Finding(3, "readSoFar.count")),
            ReadingScan.countsOfPart(source),
        )
    }

    @Test
    fun an_exception_past_its_day_far_off_or_without_an_issue_is_refused() {
        val today = LocalDate.parse("2026-12-04")
        val file = "inbox/src/main/kotlin/agency/android/inbox/InboxRead.kt"
        assertEquals(null, exceptionProblem(ReadingException(file, "2026-12-04", 1735), today))
        assertTrue(exceptionProblem(ReadingException(file, "2026-12-03", 1735), today)!!.contains("past"))
        assertTrue(exceptionProblem(ReadingException(file, "2027-02-01", 1735), today)!!.contains("later than"))
        assertTrue(exceptionProblem(ReadingException(file, "31.12.2026", 1735), today)!!.contains("not a day"))
        assertTrue(exceptionProblem(ReadingException(file, "2026-12-31", 0), today)!!.contains("issue"))
    }

    /** What is wrong with [exception] on [today], or null. */
    private fun exceptionProblem(exception: ReadingException, today: LocalDate): String? {
        val until = try {
            LocalDate.parse(exception.until)
        } catch (_: DateTimeParseException) {
            return "${exception.file}: ${exception.until} is not a day (YYYY-MM-DD)"
        }
        return when {
            exception.issue <= 0 -> "${exception.file}: name the issue that moves it"
            until.isBefore(today) -> "${exception.file}: its day ${exception.until} is past: move it, or move its day in a pull request"
            until.isAfter(LocalDate.parse(LATEST_EXCEPTION_DAY)) -> "${exception.file}: ${exception.until} is later than $LATEST_EXCEPTION_DAY"
            else -> null
        }
    }
}
