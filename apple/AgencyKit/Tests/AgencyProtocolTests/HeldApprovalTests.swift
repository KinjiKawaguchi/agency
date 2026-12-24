import Foundation
import Testing
@testable import AgencyProtocol

@Suite("HeldApproval")
struct HeldApprovalTests {
    /// `heldApproval` of `testdata/vectors.json`, made by the Rust implementation.
    private let vector = try! JSONParser.parse(Data(contentsOf: Vectors.fileURL("testdata/vectors.json")))["heldApproval"]!

    private func approval(from body: JSONValue) throws -> HeldApproval {
        func text(_ key: String) throws -> String { try #require(body[key]?.text) }
        guard case .integer(let after)? = body["after"] else { throw HeldApprovalError.malformedDigest(field: "after") }
        return HeldApproval(
            org: try text("org"), root: try text("root"), account: try text("account"), device: try text("device"), handle: try text("handle"), change: try text("change"),
            after: after, afterDigest: try text("afterDigest"), once: try text("once"), at: try text("at"), ends: try text("ends")
        )
    }

    private func made(
        org: String = "acme", root: String = "6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=", device: String = "d-a652124afda7", handle: String = "h-1",
        change: String = String(repeating: "a", count: 64), afterDigest: String = String(repeating: "0", count: 64), once: String = "00112233445566778899aabbccddeeff",
        at: String = "2026-12-17T12:00:00Z", ends: String = "2026-12-17T12:10:00Z"
    ) -> HeldApproval {
        HeldApproval(org: org, root: root, account: "alice", device: device, handle: handle, change: change, after: 2, afterDigest: afterDigest, once: once, at: at, ends: ends)
    }

    @Test("the approval of the vectors, by a phone's P-256 key and by a browser's Ed25519 key, has the node's canonical and signed text, and the node's signature verifies over ours", arguments: ["phone", "browser"])
    func vectors(who: String) throws {
        let signed = try #require(vector[who])
        let canonical = try #require(signed["canonical"]?.text)
        let built = try approval(from: JSONParser.parse(Data(canonical.utf8)))
        try built.validate()
        #expect(try CanonicalJSON.encode(built.json) == canonical)
        let text = try signedText(kind: .heldApproval, body: built.json)
        #expect(text == Data(try #require(signed["signingText"]?.text).utf8))
        let key = try DevicePublicKey(string: try #require(signed["publicKey"]?.text))
        let written = try #require(signed["signature"]?.text)
        let signature = try #require(Data(base64Encoded: written))
        #expect(key.verifies(signature, over: text))
        #expect(!key.verifies(signature, over: try signedText(kind: .device, body: built.json)), "it is no signature of another kind")
    }

    @Test("the digest of a held change is the node's, over its canonical text")
    func digest() throws {
        let change = try #require(vector["change"])
        let fields = try JSONParser.parse(Data(try #require(change["canonical"]?.text).utf8))
        #expect(try HeldApproval.changeDigest(of: fields) == change["digest"]?.text)
    }

    @Test("a one-time id is 32 lowercase hex characters, each byte written whole")
    func once() {
        #expect(HeldApproval.makeOnce(randomBytes: [0x00, 0x0f, 0xa0, 0xff]) == "000fa0ff")
        #expect(HeldApproval.makeOnce(randomBytes: [UInt8](repeating: 7, count: 16)).utf8.count == 32)
    }

    @Test("what the node would refuse is refused before Face ID")
    func invalid() throws {
        try made().validate()
        #expect(throws: HeldApprovalError.malformedID(field: "org")) { try made(org: "Acme").validate() }
        #expect(throws: HeldApprovalError.malformedID(field: "device")) { try made(device: "").validate() }
        #expect(throws: HeldApprovalError.malformedKey) { try made(root: "AAAA").validate() }
        #expect(throws: HeldApprovalError.malformedHandle) { try made(handle: "").validate() }
        #expect(throws: HeldApprovalError.malformedDigest(field: "change")) { try made(change: String(repeating: "A", count: 64)).validate() }
        #expect(throws: HeldApprovalError.malformedDigest(field: "afterDigest")) { try made(afterDigest: String(repeating: "0", count: 63)).validate() }
        #expect(throws: HeldApprovalError.malformedOnce) { try made(once: "0011").validate() }
        #expect(throws: HeldApprovalError.malformedTime) { try made(at: "now").validate() }
    }

    @Test("an approval ends after it is made, and at most ten minutes later")
    func life() throws {
        try made(ends: "2026-12-17T12:00:01Z").validate()
        for ends in ["2026-12-17T12:00:00Z", "2026-12-17T11:59:59Z", "2026-12-17T12:10:01Z"] {
            #expect(throws: HeldApprovalError.malformedTime) { try made(ends: ends).validate() }
        }
    }
}
