package agency.android.client.reading

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ReadingTest {
    private val requests = listOf("a", "b", "c")

    @Test
    fun a_count_is_a_number_only_of_the_whole() {
        assertEquals(3, Reading.Complete(requests).countOf { it.size })
        assertEquals(0, Reading.Complete(emptyList<String>()).countOf { it.size })
        assertNull(Reading.Loading.countOf<List<String>> { it.size })
        assertNull(Reading.Partial(requests, listOf(Missing("app", MissingState.Loading))).countOf { it.size })
        assertNull(Reading.Unreadable(listOf(Failure<String>("503"))).countOf<List<String>> { it.size })
    }

    @Test
    fun map_keeps_the_case() {
        val missing = listOf(Missing("app", MissingState.Unreadable, "503"))
        val failures = listOf(Failure("503", "app"))
        assertEquals(Reading.Complete(3, "a later read failed"), Reading.Complete(requests, "a later read failed").map { it.size })
        assertEquals(Reading.Partial(3, missing), Reading.Partial(requests, missing).map { it.size })
        assertEquals(Reading.Unreadable(failures), Reading.Unreadable(failures).map { _: List<String> -> 0 })
        assertEquals(Reading.Loading, Reading.Loading.map { _: List<String> -> 0 })
    }

    @Test
    fun a_read_in_parts_is_whole_only_when_every_part_is() {
        assertEquals(
            Reading.Complete(listOf(PartRead("app", 1), PartRead("web", 2))),
            readingOfParts(listOf("app" to Reading.Complete(1), "web" to Reading.Complete(2))),
        )
        assertEquals(Reading.Complete(emptyList<PartRead<String, Int>>()), readingOfParts<String, Int>(emptyList()))
    }

    @Test
    fun a_read_in_parts_names_each_part_that_is_missing_and_why() {
        val parts = listOf(
            "app" to Reading.Complete(1),
            "web" to Reading.Loading,
            "ios" to Reading.Unreadable(listOf(Failure<String>("403"))),
            "ops" to Reading.Partial(4, emptyList<Missing<String>>()),
        )
        assertEquals(
            Reading.Partial(
                listOf(PartRead("app", 1), PartRead("ops", 4)),
                listOf(
                    Missing("web", MissingState.Loading),
                    Missing("ios", MissingState.Unreadable, "403"),
                    Missing("ops", MissingState.Partial),
                ),
            ),
            readingOfParts(parts),
        )
    }

    @Test
    fun a_read_in_parts_with_none_read_is_loading_while_one_is_asked_and_unreadable_once_all_failed() {
        val failed = Reading.Unreadable(listOf(Failure<String>("503")))
        assertEquals(Reading.Loading, readingOfParts(listOf("app" to Reading.Loading, "web" to failed)))
        assertEquals(
            Reading.Unreadable(listOf(Failure("503", "app"), Failure("503", "web"))),
            readingOfParts(listOf("app" to failed, "web" to failed)),
        )
    }
}
