@testable import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

/// The rules the screens of the talk follow, which the screens only place: which agent a conversation is with, which buttons a kept message has, whether
/// this phone may write, and what a run with no window does with the messages kept on the device.
@Suite("The rules of the talk screens")
@MainActor
struct TalkRulesTests {
    private let node = FakeTalkNode(devices: try! deviceList(key: "x"))
    private let clock = TalkClock()

    private func agentJSON(team: String, talkWith: String, custody: String = #"["hardware"]"#) -> String {
        #"{"org":"acme","team":"\#(team)","teamLabel":"T \#(team)","talkWith":"\#(talkWith)","label":"\#(talkWith) of \#(team)","isAwaitingReply":false,"takesCustody":\#(custody)}"#
    }

    private func list(_ agents: [String]) -> ConversationList {
        try! JSONDecoder().decode(ConversationList.self, from: Data(#"{"agents":[\#(agents.joined(separator: ","))],"unavailable":[]}"#.utf8))
    }

    private func pending(_ number: Int, org: String = "acme") -> PendingMessage {
        let id = String(format: "%032x", number)
        let body = MessageBody(id: id, org: org, team: "app", to: "lead", text: "Message \(number)", account: "alice", at: "2026-11-24T12:00:00Z")
        return PendingMessage(signed: SignedMessage(message: body, signer: "d-1", signature: "c2ln"), agentLabel: "Lead", createdAt: clock.now)
    }

    // MARK: Which agent

    @Test("a conversation is with the agent of that team and that target, and with none when the list no longer holds it")
    func lookup() async {
        node.listAnswer = .success(list([agentJSON(team: "app", talkWith: "lead"), agentJSON(team: "web", talkWith: "lead"), agentJSON(team: "web", talkWith: "qa")]))
        let store = TalkStore(source: node, retry: .never)
        await store.refresh()
        #expect(store.agent(org: "acme", team: "web", talkWith: "lead")?.label == "lead of web", "the same target in another team is another agent")
        #expect(store.agent(org: "acme", team: "web", talkWith: "qa")?.label == "qa of web")
        #expect(store.agent(org: "acme", team: "app", talkWith: "qa") == nil && store.agent(org: "other", team: "app", talkWith: "lead") == nil)
    }

    // MARK: Which buttons

    @Test("a message not tried yet has no button, one that failed and will be tried again has send again, and one refused for good has both")
    func buttons() {
        var message = pending(1)
        #expect(!message.canSendAgain && !message.canDiscard)
        message.recordFailure(reason: "the node is not reachable", isFinal: false, retryAt: clock.now.addingTimeInterval(60))
        #expect(message.canSendAgain && !message.canDiscard, "it may be taken any moment: it is not let go of")
        message.recordFailure(reason: "only the owner writes", isFinal: true, retryAt: nil)
        #expect(message.canSendAgain && message.canDiscard)
        message.readyToSendAgain()
        #expect(!message.canSendAgain && !message.canDiscard)
    }

    // MARK: Whether to write

    @Test("without a key nothing is written, whatever the team's node takes; with one the node's custody decides")
    func access() throws {
        let takes = try JSONDecoder().decode(TalkableAgent.self, from: Data(agentJSON(team: "app", talkWith: "lead").utf8))
        let browser = try JSONDecoder().decode(TalkableAgent.self, from: Data(agentJSON(team: "app", talkWith: "lead", custody: #"["browser"]"#).utf8))
        #expect(TalkAccess.resolve(takes, deviceCustody: nil) == .noKey)
        #expect(TalkAccess.resolve(takes, deviceCustody: .hardware) == .allowed)
        #expect(TalkAccess.resolve(browser, deviceCustody: .hardware) == .notFromThisDevice)
        #expect(TalkAccess.resolve(takes, deviceCustody: .file) == .notFromThisDevice, "the key's own custody decides, not the word hardware")
        #expect(TalkAccess.resolve(takes, deviceCustody: .unknown) == .notFromThisDevice)
    }

    // MARK: A run with no window

    @Test("a run with no window sends the messages that are due, as they were signed, and says nothing to wait for")
    func runSends() async {
        let storage = MemoryMessageStorage([pending(1), pending(2)])
        let retryAt = await BackgroundSending.runMessages(storage: storage, submitter: node, now: { [clock] in clock.now })
        #expect(node.submitted.map(\.message.id) == [pending(1).id, pending(2).id] && storage.entries.isEmpty && retryAt == nil)
    }

    @Test("a message that did not get through is tried again at the time the run says; one refused for good is not sent by the next run")
    func runRetries() async {
        let storage = MemoryMessageStorage([pending(1)])
        node.submitAnswers = [.failure(NodeError.http(status: 503, message: "busy"))]
        let retryAt = await BackgroundSending.runMessages(storage: storage, submitter: node, now: { [clock] in clock.now })
        #expect(retryAt != nil && retryAt! > clock.now && storage.entries.count == 1)
        node.submitAnswers = [.failure(NodeError.http(status: 409, message: "only the owner writes"))]
        clock.advance(3600)
        let refused = await BackgroundSending.runMessages(storage: storage, submitter: node, now: { [clock] in clock.now })
        #expect(refused == nil && storage.entries.first?.isFinallyRefused == true)
        let calls = node.submitted.count
        _ = await BackgroundSending.runMessages(storage: storage, submitter: node, now: { [clock] in clock.now })
        #expect(node.submitted.count == calls, "a refusal that will not change is not sent again")
    }

    @Test("one later run is asked for at the earlier date of the decisions' and the messages', and none when neither waits")
    func earliest() {
        let (soon, later) = (clock.now.addingTimeInterval(30), clock.now.addingTimeInterval(600))
        #expect(BackgroundSending.earliest(nil, nil) == nil)
        #expect(BackgroundSending.earliest(soon, nil) == soon && BackgroundSending.earliest(nil, later) == later)
        #expect(BackgroundSending.earliest(soon, later) == soon, "the messages' date does not push the decisions' later")
        #expect(BackgroundSending.earliest(later, soon) == soon, "and the decisions' does not push the messages'")
    }
}
