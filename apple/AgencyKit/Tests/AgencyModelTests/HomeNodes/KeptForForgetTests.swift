import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

/// Forgetting a home node deletes the decisions and the messages to agents kept for its host (agency#1493). What the owner is told is the number of those the
/// node has not confirmed taking, never zero for a file that cannot be read, and with no claim about what happened to one sent earlier.
@Suite("Forgetting a node says what happens to the decisions and messages kept for it")
struct KeptForForgetTests {
    private let base = Date(timeIntervalSince1970: 1_800_000_000)

    private func pending(_ number: Int) -> PendingDecision {
        let envelope = DecisionEnvelope(
            id: "id-\(number)", kind: .answer, org: "acme", team: "app", target: "r-\(number)", text: "ok", choice: "a", account: "alice", at: "2026-11-27T10:00:00Z"
        )
        return PendingDecision(
            itemID: "acme:app:r-\(number)", signed: SignedDecision(envelope: envelope, signer: "d-1", signature: "c2ln", title: "Pay the invoice?", choiceLabel: "Approve"),
            isComment: false, createdAt: base.addingTimeInterval(TimeInterval(number))
        )
    }

    private func decisions(_ count: KeptCount) -> KeptForForget { KeptForForget(decisions: count, messages: .none) }

    private func kept(_ entries: [PendingDecision]) -> KeptCount { KeptCount(reading: { entries }) }

    @Test("none, one and many")
    func counts() {
        #expect(kept([]) == .none)
        #expect(kept([pending(1)]) == .waiting(1))
        #expect(kept([pending(1), pending(2), pending(3)]) == .waiting(3))
    }

    @Test("a decision waiting to be sent again, and one sent with no answer yet, are waiting")
    func retryingAndUnknown() {
        var retrying = pending(1)
        retrying.failedForTest(.init(reason: "HTTP 503", isFinal: false))
        var signedIn = pending(2)
        signedIn.failedForTest(.init(reason: "sign in again", isFinal: false))
        #expect(kept([retrying, signedIn, pending(3)]) == .waiting(3))
    }

    @Test("a decision the node refused for good is not waiting, and a node with only those is none")
    func refusedIsNotWaiting() {
        var refused = pending(1)
        refused.failedForTest(.init(reason: "HTTP 403", isFinal: true))
        #expect(kept([refused]) == .none)
        #expect(kept([refused, pending(2)]) == .waiting(1))
    }

    @Test("a file that cannot be read is unreadable, never none")
    func unreadable() {
        struct Unreadable: Error {}
        #expect(KeptCount(reading: { () throws -> [PendingDecision] in throw Unreadable() }) == .unreadable)
        #expect(KeptCount.unreadable.isToWarn)
        #expect(!KeptCount.none.isToWarn)
    }

    @Test("the confirmation says how many, that they are discarded and not sent again, and that what the node has cannot be recalled, and nothing of an earlier send")
    func words() throws {
        let host = "node.example.com"
        let many = try #require(Ja.HomeNodes.forgetKept(decisions(.waiting(1204)), host: host))
        #expect(many == "ホームノードが受け取ったことを確認できていない決定が 1,204 件あります。node.example.com を忘れると、このアプリに残した決定を破棄し、これ以上送りません。ホームノードがすでに受け取った決定は、取り消せません。")
        let unreadable = try #require(Ja.HomeNodes.forgetKept(decisions(.unreadable), host: host))
        #expect(unreadable == "このアプリに残した決定の数を確認できませんでした。node.example.com を忘れると、残した決定を破棄し、これ以上送りません。ホームノードがすでに受け取った決定は、取り消せません。")
        #expect(Ja.HomeNodes.forgetKept(.none, host: host) == nil)
        for sentence in [many, unreadable] {
            for claim in ["届きませんでした", "届いていません", "取り消しました", "取り消されます"] {
                #expect(!sentence.contains(claim), "no claim about an earlier send: \(claim)")
            }
        }
    }

    @Test("the message puts the decisions first and keeps what else goes; with none kept it is what it was")
    func message() {
        let host = "node.example.com"
        #expect(Ja.HomeNodes.forgetMessage(host, kept: .none) == Ja.HomeNodes.forgetExplain(host))
        #expect(Ja.HomeNodes.stopFailedMessage(host, kept: .none) == Ja.HomeNodes.stopFailed(host))
        let withKept = Ja.HomeNodes.forgetMessage(host, kept: decisions(.waiting(2)))
        #expect(withKept.hasPrefix("ホームノードが受け取ったことを確認できていない決定が 2 件あります。"))
        #expect(withKept.hasSuffix(Ja.HomeNodes.forgetExplain(host)))
        #expect(Ja.HomeNodes.stopFailedMessage(host, kept: decisions(.unreadable)).hasSuffix(Ja.HomeNodes.stopFailed(host)))
    }

    @Test("the button says it discards the decisions only when it does")
    func buttons() {
        #expect(Ja.HomeNodes.forgetConfirm(kept: .none) == "忘れる")
        #expect(Ja.HomeNodes.forgetConfirm(kept: decisions(.waiting(1))) == "決定を破棄して忘れる")
        #expect(Ja.HomeNodes.forgetConfirm(kept: decisions(.unreadable)) == "決定を破棄して忘れる")
        #expect(Ja.HomeNodes.forgetAnyway(kept: .none) == "それでも忘れる")
        #expect(Ja.HomeNodes.forgetAnyway(kept: decisions(.waiting(1))) == "決定を破棄して、それでも忘れる")
    }

    private func message(_ number: Int) -> PendingMessage {
        let body = MessageBody(id: String(format: "%032x", number), org: "acme", team: "app", to: "lead", text: "Message \(number)", account: "alice", at: "2026-11-24T12:00:00Z")
        return PendingMessage(signed: SignedMessage(message: body, signer: "d-1", signature: "c2ln"), agentLabel: "Lead", createdAt: base)
    }

    private func messages(_ count: KeptCount) -> KeptForForget { KeptForForget(decisions: .none, messages: count) }

    @Test("messages to agents are counted as decisions are: waiting ones count, a refused one does not, a file that cannot be read is unreadable")
    func messageCounts() {
        struct Unreadable: Error {}
        var refused = message(1)
        refused.recordFailure(reason: "HTTP 403", isFinal: true, retryAt: nil)
        var retrying = message(2)
        retrying.recordFailure(reason: "HTTP 503", isFinal: false, retryAt: base)
        #expect(KeptCount(reading: { [PendingMessage]() }) == .none)
        #expect(KeptCount(reading: { [refused] }) == .none)
        #expect(KeptCount(reading: { [refused, retrying, message(3)] }) == .waiting(2))
        #expect(KeptCount(reading: { () throws -> [PendingMessage] in throw Unreadable() }) == .unreadable)
    }

    @Test("something is to be told when either is kept, and nothing when neither is")
    func toWarn() {
        #expect(!KeptForForget.none.isToWarn)
        #expect(decisions(.waiting(1)).isToWarn)
        #expect(messages(.waiting(1)).isToWarn)
        #expect(messages(.unreadable).isToWarn)
        #expect(KeptForForget(decisions: .waiting(1), messages: .waiting(1)).isToWarn)
    }

    @Test("the messages are told in their own words, with no claim about one the node already has or about an earlier send")
    func messageWords() throws {
        let host = "node.example.com"
        let many = try #require(Ja.HomeNodes.forgetKept(messages(.waiting(1204)), host: host))
        #expect(many == "エージェントへのメッセージが 1,204 件、ホームノードが受け取ったことを確認できていません。node.example.com を忘れると、このアプリに残したメッセージを破棄し、これ以上送りません。")
        let unreadable = try #require(Ja.HomeNodes.forgetKept(messages(.unreadable), host: host))
        #expect(unreadable == "このアプリに残したエージェントへのメッセージの数を確認できませんでした。node.example.com を忘れると、残したメッセージを破棄し、これ以上送りません。")
        for sentence in [many, unreadable] {
            #expect(!sentence.contains("取り消せません"), "nothing says a message the node took cannot be recalled")
            for claim in ["届きませんでした", "届いていません", "取り消しました", "取り消されます"] {
                #expect(!sentence.contains(claim), "no claim about an earlier send: \(claim)")
            }
        }
    }

    @Test("with both kept, the decisions are told first, then the messages, a blank line between, and the rest of the confirmation after")
    func bothWords() throws {
        let host = "node.example.com"
        let both = KeptForForget(decisions: .waiting(2), messages: .waiting(3))
        let told = try #require(Ja.HomeNodes.forgetKept(both, host: host))
        let decisionSentence = try #require(Ja.HomeNodes.forgetKeptDecisions(.waiting(2), host: host))
        let messageSentence = try #require(Ja.HomeNodes.forgetKeptMessages(.waiting(3), host: host))
        #expect(told == decisionSentence + "\n\n" + messageSentence)
        #expect(Ja.HomeNodes.forgetMessage(host, kept: both) == told + "\n\n" + Ja.HomeNodes.forgetExplain(host))
        #expect(Ja.HomeNodes.stopFailedMessage(host, kept: both) == told + "\n\n" + Ja.HomeNodes.stopFailed(host))
        #expect(Ja.HomeNodes.forgetMessage(host, kept: messages(.waiting(3))) == messageSentence + "\n\n" + Ja.HomeNodes.forgetExplain(host))
    }

    @Test("the button names what it discards: the decisions, the messages, or both")
    func messageButtons() {
        let both = KeptForForget(decisions: .waiting(1), messages: .unreadable)
        #expect(Ja.HomeNodes.forgetConfirm(kept: messages(.waiting(1))) == "メッセージを破棄して忘れる")
        #expect(Ja.HomeNodes.forgetAnyway(kept: messages(.waiting(1))) == "メッセージを破棄して、それでも忘れる")
        #expect(Ja.HomeNodes.forgetConfirm(kept: messages(.unreadable)) == "メッセージを破棄して忘れる")
        #expect(Ja.HomeNodes.forgetConfirm(kept: both) == "破棄して忘れる")
        #expect(Ja.HomeNodes.forgetAnyway(kept: both) == "破棄して、それでも忘れる")
        #expect(Ja.HomeNodes.forgetConfirm(kept: decisions(.waiting(1))) == "決定を破棄して忘れる")
    }
}
