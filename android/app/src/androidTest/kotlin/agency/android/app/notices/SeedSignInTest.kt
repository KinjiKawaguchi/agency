package agency.android.app.notices

import agency.android.app.admission.credentials.KeptCredential
import agency.android.app.admission.credentials.androidCredentialStore
import agency.android.client.node.NodeAddress
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Not a check: the first step of `tools/notices_emulator.py`. It keeps the sign-in of the script's test node on the device as a browser sign-in would, under the device's own
 * keys, so that the app connects to that node with no browser. Everything after it is the installed app, driven from outside.
 */
@RunWith(AndroidJUnit4::class)
class SeedSignInTest {
    @Test fun keepTheTestNodesSignIn() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val address = NodeAddress.parse("https://127.0.0.1:4443")
        val store = androidCredentialStore(context)
        store.write(KeptCredential(address, "alice", "emulator-test-token"))
        assertEquals("alice", store.read(address)?.account)
    }
}
