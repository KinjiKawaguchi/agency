import Foundation
import Testing
@testable import AgencyKit

/// The token is a credential: nothing that turns it into text may carry its value.
@Suite("AccessToken is redacted when printed")
struct AccessTokenRedactionTests {
    private static let secret = "tok-0123456789abcdef-secret"
    private let token = AccessToken(value: secret, host: "node.example.com", expires: Date(timeIntervalSince1970: 1_800_000_000))

    private struct Holder {
        let token: AccessToken
        let optional: AccessToken?
        let list: [AccessToken]
        let byHost: [String: AccessToken]
    }

    private var holder: Holder { Holder(token: token, optional: token, list: [token], byHost: ["node.example.com": token]) }

    private func dumped(_ value: some Any) -> String {
        var text = ""
        dump(value, to: &text)
        return text
    }

    @Test("describing, reflecting and interpolating a token say it is redacted and never its value")
    func tokenAlone() {
        for text in [String(describing: token), String(reflecting: token), "\(token)", "\(token as Any)", token.description, token.debugDescription, dumped(token)] {
            #expect(!text.contains(Self.secret), "\(text)")
        }
        #expect(String(describing: token) == "AccessToken(redacted)" && String(reflecting: token) == "AccessToken(redacted)")
    }

    @Test("a value that holds a token, in a field, an optional, a list or a dictionary, does not print it either")
    func tokenInsideAnother() {
        let value = holder
        for text in [String(describing: value), String(reflecting: value), "\(value)", dumped(value), dumped([token]), dumped(Optional(token))] {
            #expect(!text.contains(Self.secret), "\(text)")
            #expect(text.contains("redacted") || text.contains("node.example.com"), "it still says something: \(text)")
        }
    }

    @Test("dump keeps the fields that are not secret, so a log of a token stays useful")
    func dumpKeepsTheRest() {
        let text = dumped(token)
        #expect(text.contains("node.example.com") && text.contains("expires") && !text.contains("value"))
    }

    @Test("the token still encodes and compares by its value, and the wire does not change")
    func codableUnchanged() throws {
        let data = try JSONEncoder().encode(token)
        let object = try #require(JSONSerialization.jsonObject(with: data) as? [String: Any])
        #expect(object["value"] as? String == Self.secret && object["host"] as? String == "node.example.com")
        #expect(try JSONDecoder().decode(AccessToken.self, from: data) == token)
        #expect(token != AccessToken(value: "other", host: "node.example.com", expires: token.expires))
    }
}
