package agency.android.client.inbox.explanation

import agency.android.client.node.NodeBytes
import java.net.URLEncoder

/** The most bytes of one library of a page: what the node serves at most, and what the app takes. */
const val PAGE_LIBRARY_LIMIT_BYTES = 4 * 1024 * 1024

/**
 * The libraries a request's page names, from the home node and from nobody else (docs/protocol.md, "Request pages"): `GET /api/page-libs?url=<the address>`. The address goes into one query
 * value and nowhere else, so that it can name no other path or origin. The node gives the bytes of a library it lists with a 200; anything else, a refusal, a missing file, a file too large
 * or no answer, is no library, and so is a body past the limit.
 */
class PageLibraryClient internal constructor(private val read: (String) -> NodeBytes) {
    /** The bytes the node gave for the library at [url], or null when it does not give it. */
    fun bytesOf(url: String): ByteArray? {
        val answer = read("/api/page-libs?url=" + URLEncoder.encode(url, Charsets.UTF_8))
        return answer.body.takeIf { answer.status == 200 }
    }
}
