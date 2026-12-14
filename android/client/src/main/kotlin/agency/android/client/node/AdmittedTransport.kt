package agency.android.client.node

/** The underlying transport is bound to one origin and refuses redirects. */
internal class AdmittedTransport(private val delegate: NodeTransport, private val token: String) : NodeTransport {
    init {
        requireNode(token.length in 1..16384 && token.all { it in '!'..'~' }, Failure.INVALID_INPUT)
    }
    override fun exchange(path: String, headers: Map<String, String>, body: String?): NodeResponse =
        delegate.exchange(path, headers + ("cf-access-token" to token), body)
    override fun send(method: HttpMethod, path: String, headers: Map<String, String>, body: String?): NodeResponse =
        delegate.send(method, path, headers + ("cf-access-token" to token), body)
    override fun bytes(path: String, headers: Map<String, String>, most: Int): NodeBytes =
        delegate.bytes(path, headers + ("cf-access-token" to token), most)
    override fun toString() = "AdmittedTransport(redacted)"
}
