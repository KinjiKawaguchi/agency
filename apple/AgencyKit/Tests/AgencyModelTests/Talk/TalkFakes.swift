@testable import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation

/// A node the Talk tests talk to: it answers the reads from what is set, and keeps what it is asked.
final class FakeTalkNode: MessagePoster, TalkSource, ConversationSource, @unchecked Sendable {
    private let lock = NSLock()
    var meAnswer: Me = Fixture.decode(Me.self, "me")
    var devicesAnswer: DeviceList
    var capabilities: [String] = ["agentMessages"]
    var listAnswer: Result<ConversationList, Error> = .success(ConversationList(agents: [], unavailable: []))
    var conversationAnswer: Result<ConversationAnswer, Error> = .failure(NodeError.http(status: 404, message: nil))
    var submitAnswers: [Result<MessageResult, Error>] = []
    var now = Date(timeIntervalSince1970: 1_795_521_600)
    /// What the node's reads answer with: set to fail them, as when the network is down.
    var readFailure: Error?
    private var _calls: [String] = []
    private var _submitted: [SignedMessage] = []

    init(devices: DeviceList) { devicesAnswer = devices }

    var calls: [String] { lock.withLock { _calls } }
    var submitted: [SignedMessage] { lock.withLock { _submitted } }

    private func record(_ call: String) { lock.withLock { _calls.append(call) } }

    func me() async throws -> Me { record("me"); if let readFailure { throw readFailure }; return meAnswer }
    func devices() async throws -> DeviceList { record("devices"); if let readFailure { throw readFailure }; return devicesAnswer }
    func refreshSession() async throws -> Session {
        record("session")
        if let readFailure { throw readFailure }
        return try JSONDecoder().decode(Session.self, from: Data(#"{"writeToken":"w","now":"2026-11-24T12:00:00Z"}"#.utf8))
    }
    func nodeNow() async -> Date { record("now"); return now }
    func about() async throws -> About {
        record("about")
        let json = #"{"node":"0.4.0","contracts":{"federation":[1],"signedText":[1],"runtime":[1],"clientApi":{"current":1,"oldest":1}},"capabilities":\#(String(decoding: try JSONEncoder().encode(capabilities), as: UTF8.self))}"#
        return try JSONDecoder().decode(About.self, from: Data(json.utf8))
    }
    func conversations() async throws -> ConversationList { record("conversations"); return try listAnswer.get() }
    /// What a read mark answers, and the marks it was asked for, as `org/team/talkWith through entry`.
    var markAnswers: [Result<ReadMarked, Error>] = []
    var markAnswer: Result<ReadMarked, Error> = .success(ReadMarked(unread: 0))
    private var _marks: [String] = []
    var marks: [String] { lock.withLock { _marks } }
    func markConversationRead(org: String, team: String, talkWith: String, through entry: String) async throws -> ReadMarked {
        record("mark")
        let answer = lock.withLock { () -> Result<ReadMarked, Error> in
            _marks.append("\(org)/\(team)/\(talkWith) through \(entry)")
            return markAnswers.isEmpty ? markAnswer : markAnswers.removeFirst()
        }
        return try answer.get()
    }
    func conversation(org: String, team: String, talkWith: String) async throws -> ConversationAnswer {
        record("conversation")
        return try conversationAnswer.get()
    }
    func submit(_ message: SignedMessage, org: String, team: String) async throws -> MessageResult {
        record("submit")
        let answer = lock.withLock { () -> Result<MessageResult, Error> in
            _submitted.append(message)
            return submitAnswers.isEmpty ? .success(MessageResult.queued) : submitAnswers.removeFirst()
        }
        return try answer.get()
    }
}

extension MessageResult {
    static let queued = try! JSONDecoder().decode(MessageResult.self, from: Data(#"{"outcome":"queued"}"#.utf8))
    static let delivered = try! JSONDecoder().decode(MessageResult.self, from: Data(#"{"outcome":"delivered"}"#.utf8))
}

/// This device's key, counting what it was asked to sign for.
final class CountingMessageSigner: DeviceSigner, @unchecked Sendable {
    var custody: DeviceKeyCustody { .claiming(.hardware, of: publicKey) }
    let inner: SoftwareP256Signer
    private let lock = NSLock()
    private var _reasons: [String] = []

    init() throws { inner = try SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0b, count: 32)) }
    var publicKey: DevicePublicKey { inner.publicKey }
    var reasons: [String] { lock.withLock { _reasons } }

    func sign(_ text: Data, reason: String) async throws -> Data {
        lock.withLock { _reasons.append(reason) }
        return try await inner.sign(text, reason: reason)
    }
}

/// This device's key, which does not sign: the confirmation was cancelled, Face ID is locked, or the system said something else.
final class FailingMessageSigner: DeviceSigner, @unchecked Sendable {
    var custody: DeviceKeyCustody { .claiming(.hardware, of: publicKey) }
    let inner: CountingMessageSigner
    let failure: SigningFailure

    init(inner: CountingMessageSigner, failure: SigningFailure) {
        self.inner = inner
        self.failure = failure
    }

    var publicKey: DevicePublicKey { inner.publicKey }
    func sign(_ text: Data, reason: String) async throws -> Data { throw failure }
}

/// This device's key, held back until it is released: the owner has not yet answered Face ID. Once released it signs whoever asks, so a test that wrongly lets a
/// second call through ends with two signatures and not with a hang.
final class GatedMessageSigner: DeviceSigner, @unchecked Sendable {
    var custody: DeviceKeyCustody { .claiming(.hardware, of: publicKey) }
    let inner: CountingMessageSigner
    private let lock = NSLock()
    private var isOpen = false
    private var waiting: [CheckedContinuation<Void, Never>] = []
    private var _arrived = 0

    init(inner: CountingMessageSigner) { self.inner = inner }
    var publicKey: DevicePublicKey { inner.publicKey }
    /// How many calls have asked to sign, whether or not they have been let through.
    var arrived: Int { lock.withLock { _arrived } }

    func sign(_ text: Data, reason: String) async throws -> Data {
        lock.withLock { _arrived += 1 }
        await withCheckedContinuation { (continuation: CheckedContinuation<Void, Never>) in
            let isLetThrough = lock.withLock { () -> Bool in
                if isOpen { return true }
                waiting.append(continuation)
                return false
            }
            if isLetThrough { continuation.resume() }
        }
        return try await inner.sign(text, reason: reason)
    }

    /// The owner says yes: everything waiting is signed, and so is whatever asks later.
    func release() {
        let released = lock.withLock { () -> [CheckedContinuation<Void, Never>] in
            isOpen = true
            defer { waiting = [] }
            return waiting
        }
        for continuation in released { continuation.resume() }
    }
}

final class TalkClock: @unchecked Sendable {
    private let lock = NSLock()
    /// Ten minutes after the last entry of the node's sample conversation.
    private var current = Timestamp.date(from: "2026-11-29T12:10:00Z")!
    var now: Date { lock.withLock { current } }
    func advance(_ seconds: TimeInterval) { lock.withLock { current = current.addingTimeInterval(seconds) } }
}

func deviceList(org: String = "acme", id: String = "d-a652124afda7", key: String) throws -> DeviceList {
    let json = #"{"orgs":[{"org":"\#(org)","devices":[{"addedAt":"2026-11-24T12:00:00Z","id":"\#(id)","label":"iPhone","publicKey":"\#(key)"}]}],"requests":[]}"#
    return try JSONDecoder().decode(DeviceList.self, from: Data(json.utf8))
}

func conversationAnswer(_ json: String) -> ConversationAnswer { try! JSONDecoder().decode(ConversationAnswer.self, from: Data(json.utf8)) }
func conversationList(_ json: String) -> ConversationList { try! JSONDecoder().decode(ConversationList.self, from: Data(json.utf8)) }

/// A sample the Rust tests, the web client and these tests share, in `testdata/<name>.sample.json`.
func talkSample(_ name: String, from file: String = #filePath) -> Data {
    // Tests/AgencyModelTests/Talk/<file>.swift: six levels up is the repository root.
    var url = URL(fileURLWithPath: file)
    for _ in 0..<6 { url.deleteLastPathComponent() }
    return try! Data(contentsOf: url.appendingPathComponent("testdata/\(name).sample.json"))
}

/// An answer the node really gives, recorded by the Rust tests in `testdata/client/`.
func talkClientFixture(_ name: String, from file: String = #filePath) -> Data {
    var url = URL(fileURLWithPath: file)
    for _ in 0..<6 { url.deleteLastPathComponent() }
    return try! Data(contentsOf: url.appendingPathComponent("testdata/client/\(name).json"))
}
