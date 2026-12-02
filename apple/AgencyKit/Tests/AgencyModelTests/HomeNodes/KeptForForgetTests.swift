import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

/// Forgetting a home node deletes the decisions kept for its host (agency#1493). What the owner is told is the number of those the node has not confirmed
/// taking, never zero for a file that cannot be read, and with no claim about what happened to a decision sent earlier.
@Suite("Forgetting a node says what happens to the decisions kept for it")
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

    private func kept(_ entries: [PendingDecision]) -> KeptForForget { KeptForForget(reading: { entries }) }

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
        #expect(KeptForForget(reading: { throw Unreadable() }) == .unreadable)
        #expect(KeptForForget.unreadable.isToWarn)
        #expect(!KeptForForget.none.isToWarn)
    }

    @Test("the confirmation says how many, that they are discarded and not sent again, and that what the node has cannot be recalled, and nothing of an earlier send")
    func words() throws {
        let host = "node.example.com"
        let many = try #require(Ja.HomeNodes.forgetKept(.waiting(1204), host: host))
        #expect(many == "ホームノードが受け取ったことを確認できていない決定が 1,204 件あります。node.example.com を忘れると、このアプリに残した決定を破棄し、これ以上送りません。ホームノードがすでに受け取った決定は、取り消せません。")
        let unreadable = try #require(Ja.HomeNodes.forgetKept(.unreadable, host: host))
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
        let withKept = Ja.HomeNodes.forgetMessage(host, kept: .waiting(2))
        #expect(withKept.hasPrefix("ホームノードが受け取ったことを確認できていない決定が 2 件あります。"))
        #expect(withKept.hasSuffix(Ja.HomeNodes.forgetExplain(host)))
        #expect(Ja.HomeNodes.stopFailedMessage(host, kept: .unreadable).hasSuffix(Ja.HomeNodes.stopFailed(host)))
    }

    @Test("the button says it discards the decisions only when it does")
    func buttons() {
        #expect(Ja.HomeNodes.forgetConfirm(kept: .none) == "忘れる")
        #expect(Ja.HomeNodes.forgetConfirm(kept: .waiting(1)) == "決定を破棄して忘れる")
        #expect(Ja.HomeNodes.forgetConfirm(kept: .unreadable) == "決定を破棄して忘れる")
        #expect(Ja.HomeNodes.forgetAnyway(kept: .none) == "それでも忘れる")
        #expect(Ja.HomeNodes.forgetAnyway(kept: .waiting(1)) == "決定を破棄して、それでも忘れる")
    }
}
