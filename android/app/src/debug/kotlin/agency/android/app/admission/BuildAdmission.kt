package agency.android.app.admission

import agency.android.client.node.*
import agency.android.client.pairing.*
import java.net.URI
import android.content.Context
import android.content.Intent
import agency.android.app.admission.browser.androidBrowserAdmission

internal fun buildAdmission(context: Context, release: AppRelease): Admission {
    val development = DevelopmentAdmission(release)
    val production = androidBrowserAdmission(context, release)
    return object : Admission {
        override suspend fun open(address: NodeAddress): HomeNode =
            if (address.origin.startsWith("http://")) development.open(address) else production.open(address)
        override suspend fun forget(address: NodeAddress) {
            if (address.origin.startsWith("https://")) production.forget(address)
        }
        override fun acceptCallback(intent: Intent) = production.acceptCallback(intent)
    }
}

/** Only debug builds can open disposable development nodes without admission. */
internal class DevelopmentAdmission(private val release: AppRelease) : Admission {
    override suspend fun open(address: NodeAddress): HomeNode {
        val uri = URI(address.origin)
        if (uri.scheme != "http" || uri.host !in setOf("127.0.0.1", "[::1]") || uri.port !in 4700..4799) {
            throw AdmissionUnavailable()
        }
        return ClientHomeNode(NodeClient(address, release))
    }
}
