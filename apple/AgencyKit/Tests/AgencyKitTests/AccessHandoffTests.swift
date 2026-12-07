import Foundation
import Testing
@testable import AgencyKit

@Suite("AccessHandoff")
struct AccessHandoffTests {
    private let now = Date(timeIntervalSince1970: 1_800_000_000)
    private let host = "node.example.com"

    private func token(exp: Any = 1_800_003_600, segments: Int = 3) -> String {
        let payload = try! JSONSerialization.data(withJSONObject: ["exp": exp, "email": "alice@example.com"])
        let parts = ["eyJhbGciOiJSUzI1NiJ9", Base64URL.encode([UInt8](payload)), "c2ln"]
        return parts.prefix(segments).joined(separator: ".")
    }

    private func read(_ jwt: String) throws -> AccessToken {
        try AccessHandoff.token(fromJWT: jwt, host: host, now: now)
    }

    @Test("a redeemed token is kept under the host it was redeemed at, with its own expiry")
    func redeemed() throws {
        let jwt = token()
        let kept = try read(jwt)
        #expect(kept.host == host)
        #expect(kept.value == jwt)
        #expect(kept.expires == Date(timeIntervalSince1970: 1_800_003_600))
    }

    @Test("what is not a JWT with an exp is refused", arguments: [
        "", "abc", "a.b", "a.b.c.d", "..", "a..c", "a.b c.c", "a.b+c.c", "a.%7B%7D.c", "a.e30.c",
    ])
    func malformedToken(value: String) {
        #expect(throws: AccessHandoffError.malformedToken) { try read(value) }
    }

    @Test("an empty segment, or a character a header value must not carry, is refused", arguments: [
        ".PAYLOAD.c2ln", "eyJhbGciOiJSUzI1NiJ9.PAYLOAD.", "eyJhbGciOiJSUzI1NiJ9.PAYLOAD", "eyJhbGciOiJSUzI1NiJ9.PAYLOAD.c2ln.c2ln",
        "eyJh;bGci.PAYLOAD.c2ln", "eyJhbGciOiJSUzI1NiJ9.PAYLOAD.c2ln;Path=/", "eyJhbGciOiJSUzI1NiJ9.PAYLOAD.c2ln\n",
    ])
    func segmentsAndCharacters(template: String) {
        let payload = Base64URL.encode([UInt8](#"{"exp":1800003600}"#.utf8))
        let value = template.replacingOccurrences(of: "PAYLOAD", with: payload)
        #expect(throws: AccessHandoffError.malformedToken) { try read(value) }
    }

    @Test("an exp that is not a number is refused", arguments: ["\"soon\"", "true", "null", "[1]"])
    func exoticExp(json: String) {
        let payload = Base64URL.encode([UInt8](#"{"exp":\#(json)}"#.utf8))
        #expect(throws: AccessHandoffError.malformedToken) { try read("e30.\(payload).c2ln") }
    }

    @Test("a token past its exp, or expiring this second, is refused")
    func expired() throws {
        #expect(throws: AccessHandoffError.expired) { try read(token(exp: 1_799_999_999)) }
        #expect(throws: AccessHandoffError.expired) { try read(token(exp: 1_800_000_000)) }
        _ = try read(token(exp: 1_800_000_001))
    }

    @Test("a token with too few segments is refused")
    func tooFewSegments() {
        #expect(throws: AccessHandoffError.malformedToken) { try read(token(segments: 2)) }
    }

    @Test("a fractional exp keeps its fraction")
    func fractionalExp() throws {
        #expect(try read(token(exp: 1_800_003_600.5)).expires == Date(timeIntervalSince1970: 1_800_003_600.5))
    }

    @Test("a token over the size limit is refused")
    func oversized() {
        let padding = String(repeating: "a", count: AccessHandoff.maxTokenLength)
        let big = "e30.\(Base64URL.encode([UInt8](#"{"exp":1800003600}"#.utf8))).\(padding)"
        #expect(throws: AccessHandoffError.malformedToken) { try read(big) }
    }

    @Test("a token just at the size limit is read")
    func atTheLimit() throws {
        let head = "e30.\(Base64URL.encode([UInt8](#"{"exp":1800003600}"#.utf8)))."
        let atLimit = head + String(repeating: "a", count: AccessHandoff.maxTokenLength - head.count)
        #expect(atLimit.count == AccessHandoff.maxTokenLength)
        _ = try read(atLimit)
    }
}
