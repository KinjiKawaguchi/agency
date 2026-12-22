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
 * Not a check: the first step of `tools/notices_emulator.py`, which gives the address of its test node as the argument `node`. It keeps that node's sign-in on the device
 * as a browser sign-in would, under the device's own keys, so that the app connects with no browser. Everything after it is the installed app, driven from outside.
 */
@RunWith(AndroidJUnit4::class)
class SeedSignInTest {
    @Test fun keepTheTestNodesSignIn() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val address = NodeAddress.parse(checkNotNull(InstrumentationRegistry.getArguments().getString("node")))
        val store = androidCredentialStore(context)
        store.write(KeptCredential(address, "alice", "emulator-test-token"))
        assertEquals("alice", store.read(address)?.account)
    }
}
