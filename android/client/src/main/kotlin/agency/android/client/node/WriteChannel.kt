package agency.android.client.node

/** The two steps of a write of the account's session, apart, so that a failure of the first says nothing was sent and one of the second does not. */
internal interface WriteChannel {
    /** `GET /api/session`: the write token. Nothing of the write is sent by it. */
    fun session(): NodeResponse

    /** The write itself, with the write token for the origin of the admitted node only. */
    fun send(method: HttpMethod, path: String, token: String, body: String?): NodeResponse
}
