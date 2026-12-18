package agency.android.inbox.item.explanation.page

import java.io.File
import javax.xml.parsers.DocumentBuilderFactory
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.w3c.dom.Element

/** What the library's own manifest says of the host's service: the app's merged manifest is checked in the app's tests, and this is the declaration it comes from. */
class PageHostManifestSourceTest {
    private val android = "http://schemas.android.com/apk/res/android"
    private val manifest = DocumentBuilderFactory.newInstance().apply { isNamespaceAware = true }
        .newDocumentBuilder().parse(File("src/main/AndroidManifest.xml")).documentElement

    private fun elements(name: String) = (0 until manifest.getElementsByTagName(name).length).map { manifest.getElementsByTagName(name).item(it) as Element }

    @Test fun theLibraryDeclaresTheHostAsTheOnlyServiceAndNothingElseButIt() {
        val services = elements("service")
        assertEquals(listOf("agency.android.inbox.item.explanation.page.PageHostService"), services.map { it.getAttributeNS(android, "name") })
        assertTrue(elements("activity").isEmpty() && elements("receiver").isEmpty() && elements("provider").isEmpty())
    }

    @Test fun theHostIsNotExportedHasNoIntentFilterAndRunsInItsOwnProcess() {
        val service = elements("service").single()
        assertEquals("false", service.getAttributeNS(android, "exported"))
        assertEquals(":page", service.getAttributeNS(android, "process"))
        assertEquals(0, service.getElementsByTagName("intent-filter").length)
    }
}
