package agency.android.app.held

import agency.android.app.signing.SigningFixture

/** The pinned held change of `testdata/vectors.json` (`heldApproval`), as the node answers its terms; the root key is the vector's, and the keys that sign here are throwaway software keys. */
internal object HeldTerms {
    const val HANDLE = "q3K9vW2mXa7bC4dE6fG8hJ0kL1nP5rS7tU9wY2zA4bC"
    const val DIGEST = "a9f1c636e77283b18498f751a195f0680238552f42c8be9c2c6ac94f7a13c3b2"
    const val AFTER_DIGEST = "3fd9a0763d89edfa9ac815d197c32956149d5aac51f2717a39be61970027e6db"
    const val ROOT = "6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw="

    fun json(org: String = "acme", account: String = "alice", kind: String = "clearTarget", extra: String = ""): String =
        """{"org":"$org","root":"$ROOT","account":"$account","after":2,"afterDigest":"$AFTER_DIGEST","custody":"hardware",""" +
            """"change":{"id":"$HANDLE","org":"$org","kind":"$kind","member":"alice","kpi":"activation","unit":"app",""" +
            """"receivedAt":"2026-12-17T12:00:00Z","what":"the node's own words"$extra}}"""
}

internal fun SigningFixture.approval(
    terms: String = HeldTerms.json(), at: String = "2026-12-17T12:00:00Z", ends: String = "2026-12-17T12:05:00Z", once: String = "00112233445566778899aabbccddeeff",
) = HeldApprovalToSign(context, terms, at, ends, once, "Acme", "Take the target off")
