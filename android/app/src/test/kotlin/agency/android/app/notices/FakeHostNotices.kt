package agency.android.app.notices

/** Records what the host tells the notices, and answers which home a tap may connect to. */
internal class FakeHostNotices(var home: String? = null) : HostNotices {
    val events = mutableListOf<String>()
    var onKeptHome: () -> Unit = {}
    override fun signedIn(origin: String) { events += "in $origin" }
    override fun signedOut() { events += "out" }
    override fun keptHome(): String? { events += "kept"; onKeptHome(); return home }
}
