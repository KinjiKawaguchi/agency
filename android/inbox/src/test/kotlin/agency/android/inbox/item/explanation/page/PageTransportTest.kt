package agency.android.inbox.item.explanation.page

import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.DataOutputStream
import kotlin.random.Random
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

/** What goes through the pipe to the host: a page's content comes out as it went in, and anything beyond the protocol's limits or the shape comes out as nothing. */
class PageTransportTest {
    private fun roundTrip(content: PageContent) = readContent(ByteArrayInputStream(ByteArrayOutputStream().also { writeContent(content, it) }.toByteArray()))

    private fun bytes(build: DataOutputStream.() -> Unit) = ByteArrayOutputStream().also { DataOutputStream(it).apply(build).flush() }.toByteArray()

    private fun text(data: DataOutputStream, value: String) {
        val encoded = value.toByteArray(Charsets.UTF_8)
        data.writeInt(encoded.size)
        data.write(encoded)
    }

    @Test fun contentComesOutAsItWentIn() {
        val random = Random(7)
        repeat(300) {
            val libraries = List(random.nextInt(0, MOST_LIBRARIES + 1)) { PageLibrary(randomText(random, 40), if (random.nextBoolean()) "script" else "style", randomText(random, 300)) }
            val content = PageContent(randomText(random, 2_000).ifEmpty { "x" }, randomText(random, 200), libraries)
            assertEquals(content, roundTrip(content))
        }
    }

    private fun randomText(random: Random, most: Int) = String(CharArray(random.nextInt(0, most)) { random.nextInt(0x20, 0x2fff).toChar().takeUnless { c -> c.isSurrogate() } ?: 'x' })

    @Test fun theLimitsOfTheProtocolAreTheLimitsOfTheTransport() {
        assertNotNull(roundTrip(PageContent("x".repeat(MOST_PAGE_CHARACTERS), "f".repeat(MOST_FALLBACK_CHARACTERS), emptyList())))
        assertNull(roundTrip(PageContent("x".repeat(MOST_PAGE_CHARACTERS + 1), "f", emptyList())))
        assertNull(roundTrip(PageContent("x", "f".repeat(MOST_FALLBACK_CHARACTERS + 1), emptyList())))
        assertNull(roundTrip(PageContent("", "f", emptyList())))
        val library = PageLibrary("https://cdn.jsdelivr.net/npm/a@1.0.0/a.js", "script", "x")
        assertNotNull(roundTrip(PageContent("x", "f", List(MOST_LIBRARIES) { library })))
        assertNull(roundTrip(PageContent("x", "f", List(MOST_LIBRARIES + 1) { library })))
    }

    @Test fun aLengthBeyondWhatIsLeftIsRefusedBeforeAnythingIsAllocated() {
        assertNull(readContent(ByteArrayInputStream(bytes { writeInt(Int.MAX_VALUE) })))
        assertNull(readContent(ByteArrayInputStream(bytes { writeInt(-1) })))
        assertNull(readContent(ByteArrayInputStream(bytes { writeInt(MOST_CONTENT_BYTES + 1) })))
        assertNull(readContent(ByteArrayInputStream(bytes { text(this, "x"); writeInt(Int.MAX_VALUE) })))
    }

    @Test fun theLibrariesTogetherAreBoundedByTheBudget() {
        val half = "a".repeat(MOST_CONTENT_BYTES / 2)
        val body = bytes {
            text(this, "x"); text(this, "f"); writeInt(2)
            text(this, "u"); text(this, "script"); text(this, half)
            text(this, "u"); text(this, "script"); text(this, half)
        }
        assertNull(readContent(ByteArrayInputStream(body)))
    }

    @Test fun aStreamThatEndsEarlyOrGoesOnIsRefused() {
        val whole = ByteArrayOutputStream().also { writeContent(PageContent("page", "words", emptyList()), it) }.toByteArray()
        assertNotNull(readContent(ByteArrayInputStream(whole)))
        for (cut in whole.indices) assertNull("cut at $cut", readContent(ByteArrayInputStream(whole.copyOf(cut))))
        assertNull(readContent(ByteArrayInputStream(whole + byteArrayOf(0))))
    }

    @Test fun aNumberOfLibrariesOutOfRangeIsRefused() {
        assertNull(readContent(ByteArrayInputStream(bytes { text(this, "x"); text(this, "f"); writeInt(-1) })))
        assertNull(readContent(ByteArrayInputStream(bytes { text(this, "x"); text(this, "f"); writeInt(Int.MAX_VALUE) })))
    }
}
