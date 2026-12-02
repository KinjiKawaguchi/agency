package agency.android.app.admission

import agency.android.client.node.AppRelease
import agency.android.client.node.NodeAddress
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.xmlpull.v1.XmlPullParser
import kotlinx.coroutines.runBlocking

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class ReleaseAdmissionTest {
    @Test fun releaseWithNoConfiguredHostRefusesEveryOriginBeforeNetworkAccess() {
        val admission = buildAdmission(RuntimeEnvironment.getApplication(), AppRelease("0.0.1", "1"))
        val addresses = listOf(
            "http://127.0.0.1:4700", "http://127.0.0.1:4799",
            "http://[::1]:4700", "http://[::1]:4799", "http://127.0.0.1:4800",
            "https://127.0.0.1:4700", "https://node.example",
        )
        for (address in addresses) {
            val refusal = assertThrows(AdmissionUnavailable::class.java) {
                runBlocking { admission.open(NodeAddress.parse(address)) }
            }
            assertEquals("Android sign-in is not available for this node.", refusal.message)
        }
    }

    @Test fun developmentAdapterIsNotOnTheReleaseClasspath() {
        assertThrows(ClassNotFoundException::class.java) {
            Class.forName("agency.android.app.admission.DevelopmentAdmission")
        }
    }

    @Test fun mergedManifestReferencesAConfigThatNeverAllowsCleartext() {
        val app = RuntimeEnvironment.getApplication()
        // Read the merged manifest's resource id, not an assumed resource name.
        val info = app.applicationInfo
        val resource = info.javaClass.getField("networkSecurityConfigRes").getInt(info)
        assertNotEquals("The release manifest must select its network security config", 0, resource)
        app.resources.getXml(resource).use { xml ->
            var baseCount = 0
            while (xml.next() != XmlPullParser.END_DOCUMENT) {
                if (xml.eventType != XmlPullParser.START_TAG) continue
                val cleartext = xml.getAttributeValue(null, "cleartextTrafficPermitted")
                assertTrue("No release domain may allow cleartext", cleartext == null || cleartext == "false")
                if (xml.name == "base-config") {
                    baseCount++
                    assertEquals("false", cleartext)
                }
            }
            assertEquals("Release must deny cleartext by default", 1, baseCount)
        }
    }
}
