@testable import AgencyAPI
@_spi(Testing) import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

@Suite("DeviceMessageSigner")
struct MessageSignerTests {
    private let signer: CountingMessageSigner
    private let node: FakeTalkNode

    init() throws {
        signer = try CountingMessageSigner()
        node = FakeTalkNode(devices: try deviceList(key: signer.publicKey.string))
    }

    private func draft(_ text: String = "  Where are we on the pull request?  ", org: String = "acme", inReplyTo: String? = nil) -> DraftMessage {
        DraftMessage(org: org, team: "app", talkWith: "lead", agentLabel: "Lead", text: text, inReplyTo: inReplyTo)
    }

    private func make(clock: @escaping @Sendable () -> Date = { Date() }) -> DeviceMessageSigner {
        DeviceMessageSigner(poster: node, signer: signer, randomBytes: { (0..<16).map(UInt8.init) }, clock: clock)
    }

    @Test("the message signer says where its key is kept as the key's signer says it: a key in memory is a file's, the enclave's is hardware's")
    func saysTheSignersCustody() throws {
        #expect(make().custody?.word == .hardware)
        let inMemory = DeviceMessageSigner(poster: node, signer: try SoftwareP256Signer(rawPrivateKey: Data(repeating: 7, count: 32)), randomBytes: { (0..<16).map(UInt8.init) })
        #expect(inMemory.custody == .file)
    }

    /// A signer of one key that says the custody of another key.
    private struct OtherKeysClaim: DeviceSigner {
        let inner: SoftwareP256Signer
        let claim: DeviceKeyCustody
        var publicKey: DevicePublicKey { inner.publicKey }
        var custody: DeviceKeyCustody { claim }
        func sign(_ text: Data, reason: String) async throws -> Data { try await inner.sign(text, reason: reason) }
    }

    @Test("the message signer says nothing of where its key is kept when the claim is of another key than the one that signs")
    func claimOfAnotherKey() throws {
        let signing = try SoftwareP256Signer(rawPrivateKey: Data(repeating: 7, count: 32))
        let other = try SoftwareP256Signer(rawPrivateKey: Data(repeating: 8, count: 32))
        func custody(_ claim: DeviceKeyCustody) -> DeviceKeyCustody? {
            DeviceMessageSigner(poster: node, signer: OtherKeysClaim(inner: signing, claim: claim), randomBytes: { (0..<16).map(UInt8.init) }).custody
        }
        #expect(custody(.claiming(.hardware, of: signing.publicKey))?.word == .hardware, "the claim of its own key is said")
        #expect(custody(.claiming(.hardware, of: other.publicKey)) == nil, "the claim of another key is not")
    }

    @Test("a message is made from the draft: the words trimmed, an id from the randomness, the node's time and the account, and signed by this device under the message kind")
    func signsTheDraft() async throws {
        let signed = try await make().sign(draft(inReplyTo: "r-7f3a"))
        let message = signed.message
        #expect(message.id == "000102030405060708090a0b0c0d0e0f" && message.org == "acme" && message.team == "app" && message.to == "lead")
        #expect(message.text == "Where are we on the pull request?" && message.inReplyTo == "r-7f3a")
        #expect(message.account == "alice" && message.at == Timestamp.string(from: node.now))
        #expect(signed.signer == "d-a652124afda7")
        let bytes = try signedText(kind: .message, body: message.json)
        #expect(signer.publicKey.verifies(try #require(Data(base64Encoded: signed.signature)), over: bytes))
        #expect(!signer.publicKey.verifies(try #require(Data(base64Encoded: signed.signature)), over: try signedText(kind: .envelope, body: message.json)))
        #expect(signer.reasons == [Ja.Talk.faceIDReason(agent: "Lead")])
    }

    @Test("a message with no reply carries none")
    func noReply() async throws {
        #expect(try await make().sign(draft()).message.inReplyTo == nil)
    }

    @Test("words the node or the harness would refuse are refused before the node is asked and before the owner's face is", arguments: [
        "", "  \n ", "a\u{202E}b", "a\u{7}b", String(repeating: "a", count: 4001),
    ])
    func refusesBeforeAnythingIsAsked(text: String) async {
        await #expect(throws: MessageError.self) { _ = try await make().sign(draft(text)) }
        #expect(node.calls.isEmpty && signer.reasons.isEmpty)
    }

    @Test("a device that is not among the account's in that org cannot sign, and says which org")
    func notAdded() async {
        await #expect(throws: DeviceDecisionError.notAdded(org: "other")) { _ = try await make().sign(draft(org: "other")) }
        #expect(signer.reasons.isEmpty)
    }

    @Test("what was read of the node lately is used without asking again, and the network being down uses what was read before")
    func facts() async throws {
        let clock = TalkClock()
        let signer = make(clock: { clock.now })
        _ = try await signer.sign(draft("one"))
        let reads = node.calls.filter { $0 == "me" }.count
        _ = try await signer.sign(draft("two"))
        #expect(node.calls.filter { $0 == "me" }.count == reads)
        clock.advance(SigningFacts.lifetime + 1)
        node.readFailure = URLError(.notConnectedToInternet)
        let third = try await signer.sign(draft("three"))
        #expect(third.signer == "d-a652124afda7")
    }
}
