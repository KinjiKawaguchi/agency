package agency.android.client

import agency.android.client.pairing.DeviceList
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Test

/** The time a device was added is read when it is text and left out when it is anything else, so an odd one never makes the list unreadable. */
class DeviceAddedAtTest {
    private val json = Json { ignoreUnknownKeys = true }
    private fun read(addedAt: String): String? = json.decodeFromString<DeviceList>(
        """{"orgs":[{"org":"acme","devices":[{"id":"d1","publicKey":"K","label":"PC"$addedAt}]}],"requests":[]}""").orgs.single().devices.single().addedAt

    @Test fun textIsKeptAsItIs() = assertEquals("2026-12-02T09:30:00Z", read(""","addedAt":"2026-12-02T09:30:00Z""""))
    @Test fun noFieldAndNullAreNone() { assertEquals(null, read("")); assertEquals(null, read(""","addedAt":null""")) }
    @Test fun aNumberOrAnObjectIsLeftOutAndTheDeviceStillReads() { assertEquals(null, read(""","addedAt":17""")); assertEquals(null, read(""","addedAt":{"a":1}""")) }
}
