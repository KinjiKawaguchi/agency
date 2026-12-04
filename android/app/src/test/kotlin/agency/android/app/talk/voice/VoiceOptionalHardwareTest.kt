package agency.android.app.talk.voice

import java.io.File
import javax.xml.parsers.DocumentBuilderFactory
import org.junit.Assert.assertEquals
import org.junit.Test

class VoiceOptionalHardwareTest {
    @Test fun `voice permission does not make microphone hardware required to install`() {
        val root = File(requireNotNull(System.getProperty("agency.fixtures"))).parentFile
        val document = DocumentBuilderFactory.newInstance().apply { isNamespaceAware = true }
            .newDocumentBuilder().parse(File(root, "android/app/src/main/AndroidManifest.xml"))
        val namespace = "http://schemas.android.com/apk/res/android"
        val nodes = document.getElementsByTagName("uses-feature")
        val microphones = (0 until nodes.length).map { nodes.item(it) as org.w3c.dom.Element }
            .filter { it.getAttributeNS(namespace, "name") == "android.hardware.microphone" }
        assertEquals(listOf("false"), microphones.map { it.getAttributeNS(namespace, "required") })
    }
}
