package agency.android.inbox.item.explanation.page

import android.os.Binder
import android.os.Bundle
import android.os.ParcelFileDescriptor
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class PageMessagesTest {
    private fun pipe() = ParcelFileDescriptor.open(File.createTempFile("message", ".bin"), ParcelFileDescriptor.MODE_READ_ONLY)

    private fun bundle(width: Int = 10, height: Int = 10, token: Boolean = true, display: Boolean = true, pipe: ParcelFileDescriptor? = pipe()) = Bundle().apply {
        if (display) putInt(PageMessages.DISPLAY, 3)
        if (token) putBinder(PageMessages.TOKEN, Binder())
        putInt(PageMessages.WIDTH, width)
        putInt(PageMessages.HEIGHT, height)
        pipe?.let { putParcelable(PageMessages.CONTENT, it) }
    }

    @Test fun aWholeStartIsRead() {
        val start = parseStart(bundle(width = 320, height = 480))!!
        assertEquals(listOf(3, 320, 480), listOf(start.displayId, start.width, start.height))
        assertNotNull(start.hostToken)
    }

    @Test fun aSizeAtTheEdgesOfTheRangeIsRead() {
        assertNotNull(parseStart(bundle(width = 1, height = PageMessages.MOST_EDGE)))
        assertNotNull(parseStart(bundle(width = PageMessages.MOST_EDGE, height = 1)))
    }

    @Test fun aStartWithAnythingMissingOrOutOfRangeIsNotReadAndItsPipeIsClosed() {
        val cases = listOf(
            "no token" to { p: ParcelFileDescriptor -> bundle(token = false, pipe = p) },
            "no display" to { p: ParcelFileDescriptor -> bundle(display = false, pipe = p) },
            "no width" to { p: ParcelFileDescriptor -> bundle(width = 0, pipe = p) },
            "no height" to { p: ParcelFileDescriptor -> bundle(height = 0, pipe = p) },
            "negative" to { p: ParcelFileDescriptor -> bundle(width = -5, pipe = p) },
            "wide" to { p: ParcelFileDescriptor -> bundle(width = PageMessages.MOST_EDGE + 1, pipe = p) },
            "tall" to { p: ParcelFileDescriptor -> bundle(height = PageMessages.MOST_EDGE + 1, pipe = p) },
        )
        for ((name, build) in cases) {
            val p = pipe()
            assertNull(name, parseStart(build(p)))
            assertFalse(name, p.fileDescriptor.valid())
        }
        assertNull(parseStart(bundle(pipe = null)))
        assertNull(parseStart(null))
    }

    @Test fun onlyTheAppItselfIsTheSender() {
        assertTrue(isFromThisApp(10_001, 10_001))
        assertFalse(isFromThisApp(10_002, 10_001))
        assertFalse(isFromThisApp(-1, 10_001))
    }

    @Test fun aReasonThatTravelsComesBackAsItWasAndAnUnknownOneIsABadRequest() {
        for (reason in PageUnavailable.entries) assertEquals(reason, readReason(reason.name))
        assertNull(readReason(null))
        assertEquals(PageUnavailable.BAD_REQUEST, readReason("SOMETHING_ELSE"))
    }
}
